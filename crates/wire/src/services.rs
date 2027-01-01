use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

use inventory_core::catalog::runtime::{
    CallablePlan, PlanPurpose, RuntimeCatalog, RuntimeProtocol, TagPlan,
};
use inventory_core::catalog::{Catalog, Service};
use inventory_core::record::{FieldId, MemberExclusions};
use inventory_sdk_runtime::WireProtocol;

use crate::WireError;
use crate::ir::{Binding, MemberIr, OperationIr, ServiceIr};

#[derive(Clone, Debug)]
pub struct Gate {
    signing_name: Arc<str>,
    signing_mode: inventory_core::catalog::runtime::SigningMode,
    payload_header_policy: inventory_core::catalog::runtime::PayloadHeaderPolicy,
    path_mode: inventory_core::catalog::runtime::EndpointPathMode,
    exclusions: MemberExclusions,
    snapshots: Box<[FieldId]>,
    completion: Option<FieldId>,
}

#[derive(Debug)]
pub struct Presence {
    pub protocol: WireProtocol,
    pub names: Box<[String]>,
    pub members: Box<[(FieldId, usize)]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    pub service: &'a ServiceIr,
    pub operation: &'a OperationIr,
    pub signing_name: Option<&'a str>,
    pub signing_mode: inventory_core::catalog::runtime::SigningMode,
    pub payload_header_policy: inventory_core::catalog::runtime::PayloadHeaderPolicy,
    pub path_mode: inventory_core::catalog::runtime::EndpointPathMode,
    pub exclusions: MemberExclusions,
    pub presence: Option<&'a Presence>,
    pub gated: bool,
}

struct Compiled {
    service: ServiceIr,
    gates: Box<[Option<CompiledGate>]>,
}

struct CompiledGate {
    index: usize,
    presence: Option<Presence>,
}

struct Slot<'catalog> {
    name: &'catalog str,
    service: Service<'catalog>,
    gates: Vec<(&'catalog str, Gate)>,
    compiled: OnceLock<Result<Compiled, WireError>>,
}

pub struct Services<'catalog> {
    slots: Box<[Slot<'catalog>]>,
    by_name: HashMap<&'catalog str, usize>,
    require_gate: bool,
}

impl Gate {
    fn of(plan: &CallablePlan<'_>, signing_name: Arc<str>) -> Self {
        let endpoint = match plan.purpose() {
            PlanPurpose::TagEndpoint(endpoint) => root(&endpoint.tags),
            PlanPurpose::Enumeration
            | PlanPurpose::AccountIdentity { .. }
            | PlanPurpose::RegionDiscovery { .. }
            | PlanPurpose::EndpointDiscovery => None,
        };
        let roots = plan
            .resource_emissions()
            .iter()
            .filter_map(|emission| emission.tags().and_then(root))
            .chain(endpoint);
        Self {
            signing_name,
            signing_mode: plan.signing_mode(),
            payload_header_policy: plan.payload_header_policy(),
            path_mode: plan.endpoint_path_mode(),
            exclusions: plan.excluded_members(),
            snapshots: snapshot_fields(roots),
            completion: plan
                .pagination()
                .truncated_path
                .as_ref()
                .and_then(|path| path.first().copied()),
        }
    }

    fn presence(
        &self,
        service: &ServiceIr,
        operation: &OperationIr,
    ) -> Result<Option<Presence>, WireError> {
        let protocol = match service.protocol {
            RuntimeProtocol::AwsJson10
            | RuntimeProtocol::AwsJson11
            | RuntimeProtocol::RestJson1 => WireProtocol::Json,
            RuntimeProtocol::AwsQuery => WireProtocol::QueryXml,
            RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => WireProtocol::Xml,
            RuntimeProtocol::RpcV2Cbor => return Ok(None),
        };
        let shape = service.shape(operation.output)?;
        let body = |field: &FieldId| {
            shape
                .member_by_field(*field)
                .map(|(_, member)| member)
                .filter(|member| member.binding != Binding::Payload)
        };
        let json_names = service.protocol == RuntimeProtocol::RestJson1;
        let wire = |member: &MemberIr| match protocol {
            WireProtocol::Json if json_names => member.json_name().to_owned(),
            WireProtocol::Json => member.name.to_string(),
            WireProtocol::Xml | WireProtocol::QueryXml => member.xml_name().to_owned(),
        };
        let mut names = Vec::new();
        let mut members = Vec::new();
        for member in self.snapshots.iter().filter_map(body) {
            members.push((member.field, names.len()));
            names.push(wire(member));
        }
        if let Some(member) = self.completion.as_ref().and_then(body) {
            let name = wire(member);
            let known = names.iter().position(|candidate| *candidate == name);
            let index = known.unwrap_or(names.len());
            if known.is_none() {
                names.push(name);
            }
            members.retain(|(field, _)| *field != member.field);
            members.push((member.field, index));
        }
        Ok((!names.is_empty()).then(|| Presence {
            protocol,
            names: names.into_boxed_slice(),
            members: members.into_boxed_slice(),
        }))
    }
}

fn snapshot_fields(mut roots: impl Iterator<Item = FieldId>) -> Box<[FieldId]> {
    let Some(first) = roots.next() else {
        return Box::default();
    };
    let Some(second) = roots.find(|field| *field != first) else {
        return Box::new([first]);
    };
    let mut fields = vec![first, second];
    fields.extend(roots);
    fields.sort_unstable();
    fields.dedup();
    fields.into_boxed_slice()
}

fn root(tags: &TagPlan) -> Option<FieldId> {
    match tags {
        TagPlan::List { path, .. } | TagPlan::Map { path } => path.first().copied(),
        _ => None,
    }
}

impl<'catalog> Slot<'catalog> {
    const fn new(name: &'catalog str, service: Service<'catalog>) -> Self {
        Self {
            name,
            service,
            gates: Vec::new(),
            compiled: OnceLock::new(),
        }
    }

    fn shared_signing_name(&self, name: &str) -> Arc<str> {
        self.gates
            .last()
            .into_iter()
            .chain(self.gates.first())
            .map(|(_, gate)| &gate.signing_name)
            .find(|existing| existing.as_ref() == name)
            .cloned()
            .unwrap_or_else(|| Arc::from(name))
    }

    fn compile(&self) -> Result<Compiled, WireError> {
        let service = ServiceIr::compile(self.service)?;
        let mut plans = self.gates.iter().enumerate().peekable();
        let mut gates = Vec::with_capacity(service.operations.len());
        for operation in &service.operations {
            while plans
                .next_if(|(_, (name, _))| *name < operation.name.as_ref())
                .is_some()
            {}
            let gate = match plans.next_if(|(_, (name, _))| *name == operation.name.as_ref()) {
                Some((index, (_, gate))) => Some(CompiledGate {
                    index,
                    presence: gate.presence(&service, operation)?,
                }),
                None => None,
            };
            gates.push(gate);
        }
        Ok(Compiled {
            service,
            gates: gates.into_boxed_slice(),
        })
    }

    fn compiled(&self) -> Result<&Compiled, WireError> {
        self.compiled
            .get_or_init(|| self.compile())
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl<'catalog> Services<'catalog> {
    pub fn new(catalog: Catalog<'catalog>) -> Result<Self, WireError> {
        let mut slots = catalog
            .services()?
            .map(|service| {
                let service_entry = service?;
                Ok(Slot::new(service_entry.name()?, service_entry))
            })
            .collect::<Result<Vec<_>, WireError>>()?;
        slots.sort_unstable_by_key(|slot| slot.name);
        Ok(Self::indexed(slots.into_boxed_slice(), false))
    }

    fn indexed(slots: Box<[Slot<'catalog>]>, require_gate: bool) -> Self {
        let by_name = slots
            .iter()
            .enumerate()
            .map(|(index, slot)| (slot.name, index))
            .collect();
        Self {
            slots,
            by_name,
            require_gate,
        }
    }

    fn service_index(&self, service: &str) -> Result<usize, WireError> {
        self.by_name
            .get(service)
            .copied()
            .ok_or_else(|| WireError::UnknownService {
                service: service.into(),
            })
    }

    pub fn from_runtime(runtime: &RuntimeCatalog<'catalog>) -> Result<Self, WireError> {
        Self::from_runtime_with_gate(runtime, true)
    }

    pub fn from_runtime_seed(runtime: &RuntimeCatalog<'catalog>) -> Result<Self, WireError> {
        Self::from_runtime_with_gate(runtime, false)
    }

    fn from_runtime_with_gate(
        runtime: &RuntimeCatalog<'catalog>,
        require_gate: bool,
    ) -> Result<Self, WireError> {
        let slots = runtime
            .service_views()
            .iter()
            .map(|&(name, service)| Slot::new(name, service))
            .collect();
        let mut services = Self::indexed(slots, require_gate);
        for group in runtime
            .plans()
            .chunk_by(|left, right| left.service_name() == right.service_name())
        {
            let first = group.first().ok_or(WireError::Capacity)?;
            let index = services.service_index(first.service_name())?;
            let slot = services.slots.get_mut(index).ok_or(WireError::Capacity)?;
            slot.gates
                .try_reserve_exact(group.len())
                .map_err(|_| WireError::Capacity)?;
            for plan in group {
                let operation = plan.operation().name()?;
                let signing_name = slot.shared_signing_name(plan.endpoint_signing_name());
                slot.gates.push((operation, Gate::of(plan, signing_name)));
            }
        }
        for slot in &mut services.slots {
            slot.gates.sort_unstable_by_key(|(name, _)| *name);
        }
        Ok(services)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    #[must_use]
    pub fn contains(&self, service: &str) -> bool {
        self.by_name.contains_key(service)
    }

    pub fn get(&self, service: &str) -> Result<&ServiceIr, WireError> {
        Ok(&self.found(service)?.compiled()?.service)
    }

    #[must_use]
    pub const fn requires_gate(&self) -> bool {
        self.require_gate
    }

    pub fn admit_read_operation(
        &mut self,
        service: &str,
        operation: &str,
    ) -> Result<(), WireError> {
        let index = self.service_index(service)?;
        let slot = self.slots.get_mut(index).ok_or(WireError::Capacity)?;
        let Err(position) = slot
            .gates
            .binary_search_by(|(name, _)| (*name).cmp(operation))
        else {
            return Ok(());
        };
        let mut catalog_operation = None;
        for item in slot.service.operations()? {
            let item = item?;
            let name = item.name()?;
            if name == operation {
                catalog_operation = Some(name);
                break;
            }
        }
        let Some(selected_operation) = catalog_operation else {
            return Err(WireError::UnknownOperation {
                service: service.into(),
                operation: operation.into(),
            });
        };
        let signing_name =
            slot.shared_signing_name(slot.service.signing_name()?.unwrap_or(slot.name));
        slot.gates.insert(
            position,
            (
                selected_operation,
                Gate {
                    signing_name,
                    signing_mode: inventory_core::catalog::runtime::SigningMode::SigV4,
                    payload_header_policy:
                        inventory_core::catalog::runtime::PayloadHeaderPolicy::Omit,
                    path_mode: inventory_core::catalog::runtime::EndpointPathMode::Standard,
                    exclusions: inventory_core::record::MemberExclusions::default(),
                    snapshots: Box::default(),
                    completion: None,
                },
            ),
        );
        slot.compiled.take();
        Ok(())
    }

    pub fn call(&self, service: &str, operation: &str) -> Result<Call<'_>, WireError> {
        let slot = self.found(service)?;
        let compiled = slot.compiled()?;
        let index = compiled
            .service
            .operations
            .binary_search_by(|candidate| candidate.name.as_ref().cmp(operation))
            .ok();
        let found = index.and_then(|found_pos| compiled.service.operations.get(found_pos));
        let Some(service_hit) = found else {
            return Err(WireError::UnknownOperation {
                service: service.into(),
                operation: operation.into(),
            });
        };
        let metadata = index
            .and_then(|gate_index| compiled.gates.get(gate_index))
            .and_then(Option::as_ref);
        let gate = metadata
            .and_then(|entry| slot.gates.get(entry.index))
            .map(|(_, gate)| gate);
        Ok(Call {
            service: &compiled.service,
            operation: service_hit,
            signing_name: gate
                .map(|signing_gate| signing_gate.signing_name.as_ref())
                .or(compiled.service.signing_name.as_deref()),
            signing_mode: gate.map_or(
                inventory_core::catalog::runtime::SigningMode::SigV4,
                |payload_gate| payload_gate.signing_mode,
            ),
            payload_header_policy: gate.map_or(
                inventory_core::catalog::runtime::PayloadHeaderPolicy::Omit,
                |header_gate| header_gate.payload_header_policy,
            ),
            path_mode: gate.map_or(
                inventory_core::catalog::runtime::EndpointPathMode::Standard,
                |path_gate| path_gate.path_mode,
            ),
            exclusions: gate
                .map_or_else(Default::default, |presence_gate| presence_gate.exclusions),
            presence: metadata.and_then(|entry| entry.presence.as_ref()),
            gated: gate.is_some(),
        })
    }

    fn found(&self, service: &str) -> Result<&Slot<'catalog>, WireError> {
        self.slots
            .get(self.service_index(service)?)
            .ok_or(WireError::Capacity)
    }
}

impl std::fmt::Debug for Services<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Services")
            .field("services", &self.slots.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use http::Method;
    use inventory_core::catalog::runtime::{
        EndpointPathMode, PayloadHeaderPolicy, RuntimeProtocol, SigningMode,
    };
    use inventory_core::record::{FieldId, MemberExclusions};
    use inventory_sdk_runtime::WireProtocol;

    use super::{Gate, Presence};
    use crate::ir::{
        Binding, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern,
    };

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn same<T: PartialEq + std::fmt::Debug + ?Sized>(left: &T, right: &T) -> TestResult {
        if left == right {
            Ok(())
        } else {
            Err(format!("{left:?} != {right:?}").into())
        }
    }

    fn member(name: &str, json_name: Option<&str>, xml_name: Option<&str>) -> TestResult<MemberIr> {
        Ok(MemberIr {
            field: FieldId::new(1)?,
            target: ShapeId::new(0),
            name: name.into(),
            json_name: json_name.map(Into::into),
            xml_name: xml_name.map(Into::into),
            query_name: None,
            binding: Binding::Document,
            xml_namespace: None,
            default: None,
            timestamp_format: None,
            xml_flattened: false,
            xml_attribute: false,
            host_label: false,
            streaming: false,
            required: false,
            client_optional: false,
            idempotency_token: false,
            always_emitted: false,
        })
    }

    fn service(protocol: RuntimeProtocol, member: MemberIr) -> ServiceIr {
        let operation = OperationIr {
            name: "Op".into(),
            input: ShapeId::new(0),
            output: ShapeId::new(0),
            method: Method::POST,
            uri: UriPattern::default(),
            success_code: 200,
            host_prefix: Box::default(),
            http_bound: false,
            checksum_required: false,
            s3_unwrapped_xml_output: false,
            request_compression_gzip: false,
            errors: Box::default(),
        };
        let output = ShapeIr {
            name: "Output".into(),
            kind: ShapeKind::Structure,
            xml_name: None,
            xml_namespace: None,
            timestamp_format: None,
            media_type: None,
            streaming: false,
            members: vec![member].into_boxed_slice(),
            error: None,
            always_emitted: Box::default(),
            by_name: Box::default(),
            by_json_name: Box::default(),
            by_xml_name: Box::default(),
        };
        ServiceIr {
            name: "test".into(),
            protocol,
            version: "2016-11-15".into(),
            target_prefix: "".into(),
            sdk_id: None,
            legacy: true,
            signing_name: None,
            endpoint_prefix: None,
            xml_namespace: None,
            aws_query_compatible: false,
            no_error_wrapping: false,
            operations: vec![operation].into_boxed_slice(),
            shapes: vec![output].into_boxed_slice(),
        }
    }

    fn presence(service: &ServiceIr) -> TestResult<Presence> {
        let gate = Gate {
            signing_name: "test".into(),
            signing_mode: SigningMode::SigV4,
            payload_header_policy: PayloadHeaderPolicy::Omit,
            path_mode: EndpointPathMode::Standard,
            exclusions: MemberExclusions::default(),
            snapshots: vec![FieldId::new(1)?].into_boxed_slice(),
            completion: None,
        };
        let operation = service.operation("Op").ok_or("operation is missing")?;
        gate.presence(service, operation)?
            .ok_or_else(|| "presence is missing".into())
    }

    #[test]
    fn aws_json_presence_ignores_json_name() -> TestResult {
        for protocol in [RuntimeProtocol::AwsJson10, RuntimeProtocol::AwsJson11] {
            let service = service(protocol, member("Tags", Some("tags"), None)?);
            same(&*presence(&service)?.names, &["Tags".to_owned()])?;
        }
        let rest = service(
            RuntimeProtocol::RestJson1,
            member("Tags", Some("tags"), None)?,
        );
        same(&*presence(&rest)?.names, &["tags".to_owned()])
    }

    #[test]
    fn ec2_presence_scans_members_directly_under_the_response() -> TestResult {
        let ec2 = service(
            RuntimeProtocol::Ec2Query,
            member("Tags", None, Some("tagSet"))?,
        );
        let found = presence(&ec2)?;
        same(&found.protocol, &WireProtocol::Xml)?;
        same(&*found.names, &["tagSet".to_owned()])?;
        let query = service(RuntimeProtocol::AwsQuery, member("Tags", None, None)?);
        same(&presence(&query)?.protocol, &WireProtocol::QueryXml)
    }

    #[test]
    fn snapshot_fields_are_sorted_unique_and_may_be_empty() -> TestResult {
        let low = FieldId::new(1)?;
        let high = FieldId::new(2)?;
        assert!(super::snapshot_fields(std::iter::empty()).is_empty());
        assert_eq!(&*super::snapshot_fields([high, high].into_iter()), &[high]);
        assert_eq!(
            &*super::snapshot_fields([high, high, low, high, low].into_iter()),
            &[low, high]
        );
        Ok(())
    }

    #[test]
    fn signing_names_are_shared_without_borrowing_runtime() -> TestResult {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )?;
        let services = {
            let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
            crate::Services::from_runtime(&runtime)?
        };
        let slot = services.found("ec2")?;
        let (_, first) = slot.gates.first().ok_or("missing EC2 gate")?;
        let (_, other) = slot
            .gates
            .iter()
            .skip(1)
            .find(|(_, gate)| gate.signing_name == first.signing_name)
            .ok_or("missing shared EC2 name")?;
        assert!(std::sync::Arc::ptr_eq(
            &first.signing_name,
            &other.signing_name
        ));
        assert_eq!(slot.shared_signing_name("different").as_ref(), "different");
        Ok(())
    }

    #[test]
    fn indexed_gates_match_every_runtime_plan() -> TestResult {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )?;
        let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
        let services = crate::Services::from_runtime(&runtime)?;
        let mut expected = Vec::with_capacity(runtime.plans().len());
        for plan in runtime.plans() {
            expected.push((plan.service_name(), plan.operation().name()?));
        }
        expected.sort_unstable();
        let mut actual = Vec::with_capacity(expected.len());
        for slot in &services.slots {
            assert!(slot.gates.is_sorted_by_key(|(name, _)| *name));
            actual.extend(slot.gates.iter().map(|(name, _)| (slot.name, *name)));
        }
        actual.sort_unstable();
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn call_refuses_operations_with_no_read_gate() -> TestResult {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )?;
        let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
        let services = crate::Services::from_runtime(&runtime)?;
        let direct = crate::Services::new(inventory_core::catalog::Catalog::borrow(&bytes)?)?;
        for indexed in [&services, &direct] {
            assert_eq!(indexed.len(), runtime.service_views().len());
            for &(name, _) in runtime.service_views() {
                assert!(indexed.contains(name));
                assert_eq!(indexed.found(name)?.service.name()?, name);
            }
            for missing in ["", "EC2", "not-a-service"] {
                assert!(!indexed.contains(missing));
                assert!(matches!(
                    indexed.get(missing),
                    Err(crate::WireError::UnknownService { .. })
                ));
            }
        }
        let readable = services.call("ec2", "DescribeInstances")?;
        if !readable.gated {
            return Err("DescribeInstances lost its read gate".into());
        }
        let ungated = services.call("ec2", "RunInstances")?;
        if ungated.gated {
            return Err("RunInstances unexpectedly carried a read gate".into());
        }
        Ok(())
    }

    #[test]
    fn admitted_cloudformation_template_read_receives_a_gate() -> TestResult {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )?;
        let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
        let mut services = crate::Services::from_runtime(&runtime)?;
        let before = services.call("cloudformation", "GetTemplate")?;
        if before.gated {
            return Err("GetTemplate unexpectedly carried a collection read gate".into());
        }
        services.admit_read_operation("cloudformation", "GetTemplate")?;
        let count = services.found("cloudformation")?.gates.len();
        services.admit_read_operation("cloudformation", "GetTemplate")?;
        assert!(matches!(
            services.admit_read_operation("cloudformation", "MissingOperation"),
            Err(crate::WireError::UnknownOperation { .. })
        ));
        let gates = &services.found("cloudformation")?.gates;
        assert_eq!(gates.len(), count);
        assert!(gates.is_sorted_by_key(|(name, _)| *name));
        let admitted = services.call("cloudformation", "GetTemplate")?;
        if !admitted.gated {
            return Err("admitted GetTemplate is missing its read gate".into());
        }
        let mutation = services.call("cloudformation", "CreateStack")?;
        if mutation.gated {
            return Err("CreateStack unexpectedly carried a read gate".into());
        }
        let seed = crate::Services::from_runtime_seed(&runtime)?;
        if seed.requires_gate() {
            return Err("seed services unexpectedly require a read gate".into());
        }
        if !services.requires_gate() {
            return Err("runtime services lost the read gate requirement".into());
        }
        Ok(())
    }
}
