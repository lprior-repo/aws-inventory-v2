use super::metadata::IndexedFields;
use super::{RuntimeCatalogError, metadata, validation};
use crate::{
    catalog::runtime::{ExecutionBranch, RequestRouting},
    record::{FieldId, MapRef, ValueRef},
};

#[cfg(test)]
pub(super) fn read(fields: MapRef<'_>) -> Result<RequestRouting, RuntimeCatalogError> {
    read_indexed(&IndexedFields::<27>::new(fields)?)
}

pub(super) fn read_indexed(
    fields: &IndexedFields<'_, 27>,
) -> Result<RequestRouting, RuntimeCatalogError> {
    let Some(value) = fields.get(15)? else {
        return Ok(RequestRouting::Regional);
    };
    let map = super::map(&value)?;
    match metadata::integer(map, 1)? {
        0 => {
            metadata::only_fields(map, &[1])?;
            Ok(RequestRouting::Regional)
        }
        1 => {
            metadata::only_fields(map, &[1, 2])?;
            let region = metadata::text(map, 2)?;
            crate::inventory::RegionId::parse(&region)?;
            Ok(RequestRouting::FixedRegion { region })
        }
        2 => discovered(map),
        3 => {
            metadata::only_fields(map, &[1])?;
            Ok(RequestRouting::S3Outposts)
        }
        4 => {
            metadata::only_fields(map, &[1])?;
            Ok(RequestRouting::S3ExpressControl)
        }
        5 => {
            metadata::only_fields(map, &[1])?;
            Ok(RequestRouting::S3)
        }
        6 => {
            metadata::only_fields(map, &[1])?;
            Ok(RequestRouting::S3Control)
        }
        7 => {
            metadata::only_fields(map, &[1, 2])?;
            let region = metadata::text(map, 2)?;
            crate::inventory::RegionId::parse(&region)?;
            Ok(RequestRouting::S3MultiRegionAccessPoint { region })
        }
        8.. => Err(RuntimeCatalogError::Capability),
    }
}
fn discovered(map: MapRef<'_>) -> Result<RequestRouting, RuntimeCatalogError> {
    metadata::only_fields(map, &[1, 2, 3, 4, 5, 6])?;
    let operation = metadata::text(map, 2)?;
    crate::inventory::OperationId::parse(&operation)?;
    let trusted_dns_suffix = metadata::text(map, 6)?;
    if trusted_dns_suffix != ".timestream.{region}.amazonaws.com" {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(RequestRouting::Discovered {
        operation,
        endpoints_path: metadata::id_path(metadata::list(map, 3)?)?,
        address_path: metadata::id_path(metadata::list(map, 4)?)?,
        cache_minutes_path: metadata::id_path(metadata::list(map, 5)?)?,
        trusted_dns_suffix,
    })
}
#[cfg(test)]
pub(super) fn branches(fields: MapRef<'_>) -> Result<Box<[ExecutionBranch]>, RuntimeCatalogError> {
    branches_indexed(&IndexedFields::<27>::new(fields)?)
}

pub(super) fn branches_indexed(
    fields: &IndexedFields<'_, 27>,
) -> Result<Box<[ExecutionBranch]>, RuntimeCatalogError> {
    let Some(value) = fields.get(16)? else {
        return Ok(Box::default());
    };
    let ValueRef::List(list) = value else {
        return Err(RuntimeCatalogError::Capability);
    };
    let branches = metadata::bounded(list, branch, 16)?;
    let names = branches
        .iter()
        .map(|b| &b.discriminator)
        .collect::<std::collections::BTreeSet<_>>();
    if names.len() != branches.len() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(branches.into_boxed_slice())
}
fn branch(value: &ValueRef<'_>) -> Result<ExecutionBranch, RuntimeCatalogError> {
    let map = super::map(value)?;
    metadata::only_fields(map, &[1, 2, 3, 4, 5, 6, 7])?;
    let discriminator = metadata::text(map, 1)?;
    if !valid_branch_name(&discriminator) {
        return Err(RuntimeCatalogError::Capability);
    }
    let bindings = super::bindings(metadata::list(map, 2)?)?;
    let request_region = match map.get_field(FieldId::new(4)?)? {
        None => None,
        Some(ValueRef::Text(region)) => {
            crate::inventory::RegionId::parse(region)?;
            Some(region.to_owned())
        }
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(RuntimeCatalogError::Capability),
    };
    let emission = match map.get_field(FieldId::new(5)?)? {
        None => None,
        Some(ValueRef::Int(0)) => Some(crate::catalog::runtime::Emission::EmitMetadata),
        Some(ValueRef::Int(1)) => Some(crate::catalog::runtime::Emission::DiscoveryOnly),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(RuntimeCatalogError::Capability),
    };
    let owner_service = match map.get_field(FieldId::new(7)?)? {
        None => None,
        Some(ValueRef::Text(service)) if !service.is_empty() => Some(service.into()),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(RuntimeCatalogError::Capability),
    };
    Ok(ExecutionBranch {
        discriminator,
        bindings: bindings.into_boxed_slice(),
        emission,
        row_policy: map
            .get_field(FieldId::new(6)?)?
            .as_ref()
            .map(super::row_policy::read_value)
            .transpose()?,
        scope: super::scope(metadata::integer(map, 3)?)?,
        request_region,
        owner_service,
    })
}

pub(super) fn validate(parts: &super::PlanParts<'_>) -> Result<(), RuntimeCatalogError> {
    validate_route_service(parts)?;
    validate_branch_bindings(parts)
}

fn validate_route_service(parts: &super::PlanParts<'_>) -> Result<(), RuntimeCatalogError> {
    let service = parts.service_name.as_ref();
    let valid = match &parts.routing {
        RequestRouting::Regional | RequestRouting::FixedRegion { .. } => true,
        RequestRouting::S3 => service == "s3",
        RequestRouting::S3Control | RequestRouting::S3Outposts => service == "s3-control",
        RequestRouting::S3MultiRegionAccessPoint { .. } => {
            service == "s3-control" && parts.operation.name()? == "ListMultiRegionAccessPoints"
        }
        RequestRouting::S3ExpressControl => matches!(service, "s3" | "s3-control"),
        RequestRouting::Discovered { operation, .. } => {
            operation == "DescribeEndpoints"
                && matches!(service, "timestream-write" | "timestream-query")
        }
    };
    if valid {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn validate_branch_bindings(parts: &super::PlanParts<'_>) -> Result<(), RuntimeCatalogError> {
    for branch in &parts.branches {
        for (index, binding) in branch.bindings.iter().enumerate() {
            validate_branch_binding(parts, branch, index, binding)?;
        }
    }
    Ok(())
}

fn validate_branch_binding(
    parts: &super::PlanParts<'_>,
    branch: &crate::catalog::runtime::ExecutionBranch,
    index: usize,
    binding: &crate::catalog::runtime::BindingPlan,
) -> Result<(), RuntimeCatalogError> {
    let target = super::tags::resolve(&parts.service, parts.operation.input()?, &binding.path)?;
    if let crate::catalog::runtime::BindingSource::Fixed(value) = &binding.source {
        super::fixed_input::validate(&parts.service, target, value)?;
    }
    let conflicts = parts
        .bindings
        .iter()
        .filter(|base| base.path != binding.path)
        .map(|base| base.path.as_ref())
        .chain(
            parts
                .pagination
                .tokens
                .iter()
                .map(|token| token.request_path.as_ref()),
        )
        .chain(
            parts
                .pagination
                .page_size
                .iter()
                .map(|size| size.path.as_ref()),
        )
        .chain(
            branch
                .bindings
                .iter()
                .take(index)
                .map(|earlier| earlier.path.as_ref()),
        );
    if conflicts
        .into_iter()
        .any(|prior| binding.path.starts_with(prior) || prior.starts_with(&binding.path))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

pub(super) fn validate_plans(
    plans: &[super::CallablePlan<'_>],
    indices: &super::dependencies::PlanIndex<'_>,
) -> Result<(), RuntimeCatalogError> {
    for plan in plans {
        validate_discovered_plan(plans, indices, plan)?;
    }
    Ok(())
}

fn validate_discovered_plan(
    plans: &[super::CallablePlan<'_>],
    indices: &super::dependencies::PlanIndex<'_>,
    plan: &super::CallablePlan<'_>,
) -> Result<(), RuntimeCatalogError> {
    let RequestRouting::Discovered {
        operation,
        endpoints_path,
        address_path,
        cache_minutes_path,
        ..
    } = plan.routing()
    else {
        return Ok(());
    };
    let discovery = indices
        .get(plan.service_name(), operation.as_str())
        .and_then(|index| plans.get(index))
        .ok_or(RuntimeCatalogError::Capability)?;
    if !matches!(
        discovery.purpose(),
        crate::catalog::runtime::PlanPurpose::EndpointDiscovery
    ) || !matches!(discovery.routing(), RequestRouting::Regional)
        || !discovery.branches().is_empty()
        || endpoints_path.is_empty()
        || address_path.is_empty()
        || cache_minutes_path.is_empty()
    {
        return Err(RuntimeCatalogError::Capability);
    }
    let service = &discovery.service();
    let target = super::tags::resolve(service, discovery.operation().output()?, endpoints_path)?;
    let item = super::tags::list_element(service, target)?;
    let address = super::tags::resolve(service, item, address_path)?;
    let cache = super::tags::resolve(service, item, cache_minutes_path)?;
    if !validation::text_kind(super::tags::target_kind(service, address)?)
        || !matches!(
            super::tags::target_kind(service, cache)?,
            "integer" | "long" | "short"
        )
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

pub(super) fn valid_branch_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Key, Record, RecordError, Value};
    use std::collections::BTreeMap;
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn object<const N: usize>(entries: [(u32, Value); N]) -> Result<Value, RecordError> {
        let inner_entries = entries
            .into_iter()
            .map(|(id, value)| Ok((Key::Field(FieldId::new(id)?), value)))
            .collect::<Result<BTreeMap<_, _>, RecordError>>()?;
        Ok(Value::Map(inner_entries))
    }
    fn route(value: Value) -> Result<Record, RecordError> {
        Record::encode(&object([(15, value)])?)
    }
    fn variant(name: &str, bindings: Vec<Value>) -> Result<Value, RecordError> {
        object([
            (1, Value::Text(name.to_owned())),
            (2, Value::List(bindings)),
            (3, Value::Int(0)),
        ])
    }
    #[test]
    fn routing_metadata_preserves_explicit_s3_endpoint_policies() -> TestResult {
        let policies = [
            (3, RequestRouting::S3Outposts),
            (4, RequestRouting::S3ExpressControl),
            (5, RequestRouting::S3),
            (6, RequestRouting::S3Control),
            (
                7,
                RequestRouting::S3MultiRegionAccessPoint {
                    region: "us-west-2".to_owned(),
                },
            ),
        ];
        policies.into_iter().try_for_each(|(tag, expected)| {
            let metadata = match expected {
                RequestRouting::S3MultiRegionAccessPoint { ref region } => {
                    object([(1, Value::Int(tag)), (2, Value::Text(region.clone()))])?
                }
                _ => object([(1, Value::Int(tag))])?,
            };
            let record = route(metadata)?;
            assert_eq!(read(record.root())?, expected);
            Ok(())
        })
    }
    #[test]
    fn routing_metadata_rejects_malformed_multi_region_and_extra_fields() -> TestResult {
        let missing_region = route(object([(1, Value::Int(7))])?)?;
        assert!(read(missing_region.root()).is_err());
        let empty_region = route(object([
            (1, Value::Int(7)),
            (2, Value::Text(String::new())),
        ])?)?;
        assert!(read(empty_region.root()).is_err());
        for tag in [5, 6] {
            let record = route(object([
                (1, Value::Int(tag)),
                (2, Value::Text("us-west-2".to_owned())),
            ])?)?;
            assert!(read(record.root()).is_err(), "tag {tag}");
        }
        let unknown_tag = route(object([(1, Value::Int(8))])?)?;
        assert!(read(unknown_tag.root()).is_err());
        Ok(())
    }
    #[test]
    fn routing_metadata_rejects_unknown_fields_and_untrusted_discovery_suffix() -> TestResult {
        let record = route(object([
            (1, Value::Int(0)),
            (2, Value::Text("unexpected".to_owned())),
        ])?)?;
        assert!(read(record.root()).is_err());
        let next_record = route(object([
            (1, Value::Int(1)),
            (2, Value::Text(String::new())),
        ])?)?;
        assert!(read(next_record.root()).is_err());
        for suffix in [
            ".evil.example",
            "timestream.{region}.amazonaws.com",
            ".timestream.{region}.amazonaws.com.evil.example",
        ] {
            let candidate_record = route(object([
                (1, Value::Int(2)),
                (2, Value::Text("DescribeEndpoints".to_owned())),
                (3, Value::List(vec![Value::Int(1)])),
                (4, Value::List(vec![Value::Int(2)])),
                (5, Value::List(vec![Value::Int(3)])),
                (6, Value::Text(suffix.to_owned())),
            ])?)?;
            assert!(read(candidate_record.root()).is_err(), "{suffix}");
        }
        let routed_record = route(object([
            (1, Value::Int(2)),
            (2, Value::Text("DescribeEndpoints".to_owned())),
            (3, Value::List(vec![Value::Int(1)])),
            (4, Value::List(vec![Value::Int(2)])),
            (5, Value::List(vec![Value::Int(3)])),
            (
                6,
                Value::Text(".timestream.{region}.amazonaws.com".to_owned()),
            ),
        ])?)?;
        assert!(matches!(
            read(routed_record.root())?,
            RequestRouting::Discovered { .. }
        ));
        Ok(())
    }
    #[test]
    fn branch_metadata_rejects_duplicate_names_unknown_bindings_and_unbounded_variants()
    -> TestResult {
        let record = Record::encode(&object([(
            16,
            Value::List(vec![
                variant("ACCOUNT", vec![])?,
                variant("RESOURCE", vec![])?,
            ]),
        )])?)?;
        assert_eq!(branches(record.root())?.len(), 2);
        for values in [
            vec![variant("ACCOUNT", vec![])?, variant("ACCOUNT", vec![])?],
            vec![variant("../ACCOUNT", vec![])?],
            vec![variant(
                "ACCOUNT",
                vec![object([
                    (1, Value::List(vec![Value::Int(1)])),
                    (2, Value::Int(i64::MAX)),
                ])?],
            )?],
            (0..17)
                .map(|index| variant(&format!("branch{index}"), vec![]))
                .collect::<Result<Vec<_>, _>>()?,
        ] {
            let resolved_record = Record::encode(&object([(16, Value::List(values))])?)?;
            assert!(branches(resolved_record.root()).is_err());
        }
        Ok(())
    }
}
