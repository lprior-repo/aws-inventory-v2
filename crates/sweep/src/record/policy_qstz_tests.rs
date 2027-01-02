mod endpoints;
mod identity;
mod persistence;
mod routing_cases;
mod sources;
use persistence::persist;

use super::*;
use catalog_tool::{endpoints as catalog_endpoints, kind_map, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{CallablePlan, RuntimeCatalog},
    inventory::{Observation, ResourceKey},
    record::Value,
};
use std::{collections::BTreeMap, sync::LazyLock};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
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
static SDK_RUNTIME: LazyLock<Result<tokio::runtime::Runtime, std::io::Error>> =
    LazyLock::new(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
    });

fn bytes() -> TestResult<&'static [u8]> {
    CATALOG
        .as_ref()
        .map(Vec::as_slice)
        .map_err(|error| error.to_string().into())
}

fn compile() -> TestResult<Vec<u8>> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("source");
    let embedded = overlay::embedded()?;
    let mut policies = Vec::new();
    for (service, date, operations) in [
        (
            "s3-control",
            "2018-08-20",
            &[
                "ListAccessPoints",
                "ListRegionalBuckets",
                "ListAccessPointsForDirectoryBuckets",
                "ListMultiRegionAccessPoints",
            ][..],
        ),
        ("s3", "2006-03-01", &["ListBuckets"][..]),
        (
            "transfer",
            "2018-11-05",
            &["ListServers", "ListAgreements", "DescribeAgreement"][..],
        ),
        ("outposts", "2019-12-03", &["ListOutposts"][..]),
        (
            "route-53",
            "2013-04-01",
            &[
                "ListHostedZones",
                "GetHostedZone",
                "ListReusableDelegationSets",
                "GetReusableDelegationSet",
                "ListTrafficPolicyInstancesByHostedZone",
            ][..],
        ),
        (
            "sns",
            "2010-03-31",
            &[
                "ListTopics",
                "ListSubscriptions",
                "GetSubscriptionAttributes",
                "GetTopicAttributes",
            ][..],
        ),
        (
            "sqs",
            "2012-11-05",
            &["ListQueues", "GetQueueAttributes"][..],
        ),
        (
            "wafv2",
            "2019-07-29",
            &[
                "ListWebACLs",
                "GetWebACL",
                "ListIPSets",
                "ListRegexPatternSets",
                "ListRuleGroups",
                "ListTagsForResource",
            ][..],
        ),
        (
            "timestream-write",
            "2018-11-01",
            &[
                "DescribeEndpoints",
                "ListDatabases",
                "DescribeDatabase",
                "ListTables",
                "DescribeTable",
            ][..],
        ),
        (
            "timestream-query",
            "2018-11-01",
            &[
                "DescribeEndpoints",
                "ListScheduledQueries",
                "DescribeScheduledQuery",
            ][..],
        ),
    ] {
        crate::pinned_model::install(&source.join("models"), service, date, operations)?;
        let policy = embedded
            .iter()
            .find(|candidate| candidate.service() == service)
            .ok_or("production service absent")?;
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
        policies.push(overlay::ServiceOverlay::new(service, selected)?);
    }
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
        &catalog_endpoints::verified_endpoints(&source)?,
    )?)
}

fn decode(plan: &CallablePlan<'_>, body: &[u8]) -> TestResult<Record> {
    let request = request_bindings(plan, &[])?;
    decode_with(plan, &request, body)
}

fn decode_with(plan: &CallablePlan<'_>, request: &Record, body: &[u8]) -> TestResult<Record> {
    Ok(run_sdk(plan, request, body.to_vec())?.0)
}
async fn decode_with_async(
    plan: &CallablePlan<'_>,
    request: &Record,
    body: &[u8],
) -> TestResult<Record> {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let (page, _) =
        crate::sdk_test_support::invoke_replay(&catalog, plan, "us-east-1", request, body.to_vec())
            .await?;
    Ok(page.record)
}
async fn decode_async(plan: &CallablePlan<'_>, body: &[u8]) -> TestResult<Record> {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let bindings = request_bindings(plan, &[])?;
    let (page, _) = crate::sdk_test_support::invoke_replay(
        &catalog,
        plan,
        "us-east-1",
        &bindings,
        body.to_vec(),
    )
    .await?;
    Ok(page.record)
}

fn request_bindings(
    plan: &CallablePlan<'_>,
    fields: &[super::super::input::InputField],
) -> TestResult<Record> {
    let account = AccountId::parse("123456789012")?;
    let region = inventory_core::inventory::Region::Regional(RegionId::parse("us-east-1")?);
    let base = if super::super::input::requires_parent(plan) {
        Record::encode(&Value::Map(BTreeMap::new()))?
    } else {
        super::super::input::root_bindings(plan, Some(&account), Some(&region))?
    };
    Ok(super::super::input::merge_input(&base, fields)?)
}

fn request(
    plan: &CallablePlan<'_>,
    fields: &[super::super::input::InputField],
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    request_in_region(plan, fields, "us-east-1")
}

fn request_in_region(
    plan: &CallablePlan<'_>,
    fields: &[super::super::input::InputField],
    region: &str,
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    let bindings = request_bindings(plan, fields)?;
    let body = empty_response(plan)?;
    Ok(run_sdk_in_region(plan, region, &bindings, body)?.1)
}

async fn request_async(
    plan: &CallablePlan<'_>,
    fields: &[super::super::input::InputField],
) -> TestResult<crate::sdk_test_support::CapturedRequest> {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let bindings = request_bindings(plan, fields)?;
    let (_, wire) = crate::sdk_test_support::invoke_replay(
        &catalog,
        plan,
        "us-east-1",
        &bindings,
        empty_response(plan)?,
    )
    .await?;
    Ok(wire)
}

fn run_sdk(
    plan: &CallablePlan<'_>,
    request: &Record,
    body: Vec<u8>,
) -> TestResult<(Record, crate::sdk_test_support::CapturedRequest)> {
    run_sdk_in_region(plan, "us-east-1", request, body)
}

fn run_sdk_in_region(
    plan: &CallablePlan<'_>,
    region: &str,
    request: &Record,
    body: Vec<u8>,
) -> TestResult<(Record, crate::sdk_test_support::CapturedRequest)> {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    match &*SDK_RUNTIME {
        Ok(runtime) => runtime
            .block_on(crate::sdk_test_support::invoke_replay(
                &catalog, plan, region, request, body,
            ))
            .map(|(page, wire)| (page.record, wire)),
        Err(error) => Err(std::io::Error::new(error.kind(), error.to_string()).into()),
    }
}

fn empty_response(plan: &CallablePlan<'_>) -> TestResult<Vec<u8>> {
    use inventory_core::catalog::runtime::RuntimeProtocol;

    match plan.protocol() {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => {
            Ok(b"{}".to_vec())
        }
        RuntimeProtocol::AwsQuery => Ok(format!(
            "<{0}Response><{0}Result/></{0}Response>",
            plan.operation_name()
        )
        .into_bytes()),
        RuntimeProtocol::RestXml
            if plan.service_name() == "s3" && plan.operation_name() == "ListBuckets" =>
        {
            Ok(b"<ListAllMyBucketsResult/>".to_vec())
        }
        RuntimeProtocol::RestXml if plan.service_name() == "route-53" => {
            Ok(format!("<{}Response/>", plan.operation_name()).into_bytes())
        }
        RuntimeProtocol::RestXml => Ok(format!("<{}Result/>", plan.operation_name()).into_bytes()),
        RuntimeProtocol::RpcV2Cbor | RuntimeProtocol::Ec2Query => {
            Err("unsupported qstz SDK fixture protocol".into())
        }
    }
}

fn observations_with_request(
    plan: &CallablePlan<'_>,
    rows: Vec<Record>,
    request: &Record,
) -> TestResult<Vec<Observation>> {
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    rows.into_iter()
        .map(|row| {
            let resolved_row = super::super::resource_projection::project(plan, &row)?;
            let key = ResourceKey {
                account: account.clone(),
                region: inventory_core::inventory::Region::Regional(region.clone()),
                kind: plan.kind().clone(),
                id: resource_id_with_context(
                    &resolved_row,
                    plan.identity(),
                    Some(IdentityContext {
                        account: &account,
                        region: &region,
                    }),
                    &inventory_core::inventory::DiscoveryContext::empty(),
                    request,
                )?,
            };
            Ok(
                Observation::new(key, resolved_row, plan.hash_exclusions(), None)?
                    .with_facet_precedence(plan.facet_precedence()),
            )
        })
        .collect()
}

fn child_fields<'catalog>(
    catalog: &RuntimeCatalog<'catalog>,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
    row: &Record,
) -> TestResult<Vec<super::super::input::InputField>> {
    child_fields_optional(catalog, parent, child, row)?
        .ok_or_else(|| "required compiled child binding absent".into())
}

fn child_fields_optional<'catalog>(
    catalog: &RuntimeCatalog<'catalog>,
    parent: &CallablePlan<'catalog>,
    child: &CallablePlan<'catalog>,
    row: &Record,
) -> TestResult<Option<Vec<super::super::input::InputField>>> {
    use super::super::execution::page::child::{Context, RowContext, resolve_binding};
    use inventory_core::inventory::{DiscoveryContext, OperationId, Region, ScopeKey, ServiceId};
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-east-1")?;
    let sweep = inventory_engine::inventory::SweepId::new("qstz-bindings".to_owned())?;
    let scope = ScopeKey::new(
        account.clone(),
        Region::Regional(region.clone()),
        ServiceId::parse(parent.service_name())?,
        OperationId::parse(parent.operation_name())?,
        None,
    )?;
    let ancestry = DiscoveryContext::empty();
    let consumers = super::super::execution::page::consumer_index::ConsumerIndex::build(catalog)?;
    let context = Context::new(parent, &sweep, &account, &region, &consumers);
    let inner_row = RowContext {
        row,
        parent: None,
        scope: &scope,
        ancestry: &ancestry,
    };
    let mut fields = Vec::new();
    for binding in child.bindings() {
        let (_, value) = resolve_binding(&context, &region, &inner_row, &binding.source)?;
        let Some(present_value) = value else {
            return Ok(None);
        };
        fields.push(super::super::input::InputField {
            path: binding.path.clone(),
            value: present_value,
        });
    }
    Ok(Some(fields))
}
