use super::*;
mod persistence;
use catalog_tool::{endpoints, kind_map, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{BindingSource, PlanScope},
    inventory::{Observation, ResourceKey},
    record::Value,
};
pub(super) use persistence::persist;
use std::{collections::BTreeMap, sync::LazyLock};

const SERVICES: &[(&str, &str, &[&str])] = &[
    ("schemas", "2019-12-02", &["ListRegistries", "ListSchemas"]),
    ("elasticsearch-service", "2015-01-01", &["ListDomainNames"]),
    ("opensearch", "2021-01-01", &["ListDomainNames"]),
    (
        "databrew",
        "2017-07-25",
        &["ListJobs", "ListProjects", "ListRulesets", "ListSchedules"],
    ),
    (
        "database-migration-service",
        "2016-01-01",
        &["DescribeReplicationInstances", "DescribeInstanceProfiles"],
    ),
    (
        "ecr",
        "2015-09-21",
        &["DescribeRepositories", "DescribeImages"],
    ),
    (
        "datazone",
        "2018-05-10",
        &["ListDomains", "ListProjects", "ListEnvironments"],
    ),
    (
        "iot",
        "2015-05-28",
        &[
            "ListSecurityProfiles",
            "ListCustomMetrics",
            "ListDimensions",
        ],
    ),
    (
        "iottwinmaker",
        "2021-11-29",
        &["ListWorkspaces", "ListEntities"],
    ),
    ("greengrassv2", "2020-11-30", &["ListDeployments"]),
    (
        "global-accelerator",
        "2018-08-08",
        &[
            "ListAccelerators",
            "ListCustomRoutingAccelerators",
            "ListCrossAccountAttachments",
            "DescribeAccelerator",
            "ListTagsForResource",
            "ListListeners",
            "ListEndpointGroups",
            "ListCustomRoutingListeners",
            "ListCustomRoutingEndpointGroups",
        ],
    ),
    (
        "iam",
        "2010-05-08",
        &["ListRoles", "GetRole", "ListRoleTags"],
    ),
    ("kafka", "2018-11-14", &["ListClustersV2"]),
    ("docdb", "2014-10-31", &["DescribeDBClusters"]),
];
#[derive(Clone, Debug)]
struct CatalogError(String);

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogError(error.to_string())));

pub(crate) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned production-policy fixture failed: {error}").into()),
    }
}

fn compile() -> TestResult<Vec<u8>> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("source");
    let embedded = overlay::embedded()?;
    let policies = SERVICES
        .iter()
        .map(|(service, date, operations)| {
            crate::pinned_model::install(&source.join("models"), service, date, operations)?;
            let policy = embedded
                .iter()
                .find(|policy| policy.service() == *service)
                .ok_or("production service overlay absent")?;
            let selected = operations
                .iter()
                .map(|operation| {
                    let key = overlay::OperationName::new(operation)?;
                    Ok((
                        *operation,
                        policy
                            .operations()
                            .get(&key)
                            .ok_or("production operation absent")?
                            .clone(),
                    ))
                })
                .collect::<TestResult<Vec<_>>>()?;
            Ok(overlay::ServiceOverlay::new(service, selected)?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let checked = overlay::check_policies(
        &source,
        &policies,
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let fields = smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?;
    let base = smithy::build_catalog(&source, &fields, "a1da0bc9d6861a87acff780146319b8a05e48b59")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    Ok(runtime_catalog::augment(
        &base,
        &checked,
        &kinds,
        &endpoints::verified_endpoints(&source)?,
    )?)
}

pub(crate) fn plan<'r, 'a>(
    catalog: &'r RuntimeCatalog<'a>,
    service: &str,
    operation: &str,
) -> TestResult<&'r CallablePlan<'a>> {
    catalog
        .lookup(service, operation)
        .ok_or_else(|| format!("missing production plan {service}.{operation}").into())
}

pub(crate) fn decode(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    body: &[u8],
) -> TestResult<Record> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::Regional(RegionId::parse("us-east-1")?);
    let request = if input::requires_parent(plan) {
        Record::encode(&Value::Map(BTreeMap::new()))?
    } else {
        input::root_bindings(plan, Some(&account), Some(&region))?
    };
    decode_with_request(catalog, plan, &request, body)
}

pub(crate) fn decode_with_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    request: &Record,
    body: &[u8],
) -> TestResult<Record> {
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            let (page, _) = runtime
                .block_on(crate::sdk_test_support::invoke_replay(
                    catalog,
                    plan,
                    "us-east-1",
                    request,
                    body.to_vec(),
                ))
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(page.record)
        });
        worker
            .join()
            .map_err(|_| -> Box<dyn std::error::Error> { "SDK replay worker panicked".into() })?
            .map_err(std::io::Error::other)
            .map_err(Into::into)
    })
}

pub(crate) fn rows(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    body: &[u8],
) -> TestResult<Vec<Record>> {
    Ok(item_records(&decode(catalog, plan, body)?, plan.items())?)
}
pub(crate) fn rows_with_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    request: &Record,
    body: &[u8],
) -> TestResult<Vec<Record>> {
    Ok(item_records(
        &decode_with_request(catalog, plan, request, body)?,
        plan.items(),
    )?)
}
pub(super) fn request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    fields: &[input::InputField],
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::Regional(RegionId::parse("us-east-1")?);
    let base = if input::requires_parent(plan) {
        Record::encode(&Value::Map(BTreeMap::new()))?
    } else {
        input::root_bindings(plan, Some(&account), Some(&region))?
    };
    let request = input::merge_input(&base, fields)?;
    let body = match plan.protocol() {
        inventory_core::catalog::runtime::RuntimeProtocol::AwsJson10
        | inventory_core::catalog::runtime::RuntimeProtocol::AwsJson11
        | inventory_core::catalog::runtime::RuntimeProtocol::RestJson1 => b"{}".to_vec(),
        inventory_core::catalog::runtime::RuntimeProtocol::AwsQuery => format!(
            "<{0}Response><{0}Result/></{0}Response>",
            plan.operation_name()
        )
        .into_bytes(),
        _ => return Err("unsupported DFGK SDK fixture protocol".into()),
    };
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            runtime
                .block_on(crate::sdk_test_support::invoke_replay(
                    catalog,
                    plan,
                    "us-east-1",
                    &request,
                    body,
                ))
                .map(|(_, captured)| captured)
                .map_err(|error| error.to_string())
        });
        worker
            .join()
            .map_err(|_| -> Box<dyn std::error::Error> { "SDK replay worker panicked".into() })?
            .map_err(std::io::Error::other)
            .map_err(Into::into)
    })
}

pub(super) fn parent_fields(
    child: &CallablePlan<'_>,
    parent: &CallablePlan<'_>,
    row: &Record,
) -> TestResult<Vec<input::InputField>> {
    child
        .bindings()
        .iter()
        .map(|binding| {
            let BindingSource::Operation {
                service,
                operation,
                path,
            } = &binding.source
            else {
                return Err("expected reviewed operation parent binding".into());
            };
            if service.as_ref() != parent.service_name()
                || operation.as_ref() != parent.operation_name()
            {
                return Err("binding selected wrong parent operation".into());
            }
            let value = path_value(row.root(), path)?
                .ok_or("required parent value absent")?
                .to_value()?;
            Ok(input::InputField {
                path: binding.path.clone(),
                value,
            })
        })
        .collect()
}

pub(crate) fn observations(
    plan: &CallablePlan<'_>,
    rows: Vec<Record>,
) -> TestResult<Vec<Observation>> {
    rows.into_iter()
        .map(|row| {
            let key = ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: if plan.scope() == PlanScope::Account {
                    Region::Global
                } else {
                    Region::Regional(RegionId::parse("us-east-1")?)
                },
                kind: super::super::super::resource_projection::classify(plan, &row)?,
                id: resource_id(&row, plan.identity(), None)?,
            };
            let projected = super::super::super::resource_projection::project(plan, &row)?;
            Ok(
                Observation::new(key, projected, plan.hash_exclusions(), None)?
                    .with_facet_precedence(plan.facet_precedence()),
            )
        })
        .collect()
}
