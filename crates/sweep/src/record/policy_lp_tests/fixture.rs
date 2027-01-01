use super::super::{IdentityContext, item_records, path_value, resource_id, tag_observation};
use catalog_tool::{classes::DenyList, endpoints, kind_map, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{BindingSource, CallablePlan, RuntimeCatalog},
    inventory::{
        AccountId, Observation, OperationId, Region, RegionId, ResourceKey, ScopeKey, ServiceId,
    },
    record::{Exclusions, Record},
};
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, SweepId, WorkSpec};
use inventory_harness::postgres::TestDatabase;
use serde_json::json;
use std::{collections::BTreeMap, error::Error, fs, path::Path};

pub(crate) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(crate) fn compiled(
    service: &str,
    version: &str,
    operations: &[&str],
    kind: &str,
) -> TestResult<Vec<u8>> {
    compiled_with_operation(service, version, operations, kind, |_, _| {})
}

pub(crate) fn compiled_with_operation(
    service: &str,
    version: &str,
    operations: &[&str],
    kind: &str,
    mutate: impl Fn(&str, &mut overlay::OperationOverlay),
) -> TestResult<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = tempfile::tempdir()?;
    crate::pinned_model::install(&source.path().join("models"), service, version, operations)?;
    let embedded = overlay::embedded()?;
    let service_policy = embedded
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or("service absent")?;
    let policies = operations
        .iter()
        .map(|name| {
            let mut policy = service_policy
                .operations()
                .iter()
                .find(|(key, _)| key.as_str() == *name)
                .map(|(_, policy)| policy.clone())
                .ok_or("operation absent")?;
            mutate(name, &mut policy);
            Ok((*name, policy))
        })
        .collect::<TestResult<Vec<_>>>()?;
    let resolved_policies = [overlay::ServiceOverlay::new(service, policies)?];
    let checked = overlay::check_policies(source.path(), &resolved_policies, &DenyList::builtin())?;
    let registry =
        smithy::Registry::parse(&fs::read_to_string(root.join("catalog/field-ids.txt"))?)?;
    let base = smithy::build_catalog(source.path(), &registry, "lp-extraction-regression")?;
    let kinds = kind_map::embedded(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/cloudcontrol-universal.json"
    )))?;
    let endpoints = BTreeMap::from([(service.to_owned(), endpoint(service)?)]);
    let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let first = operations.first().ok_or("fixture needs an operation")?;
    assert_eq!(
        runtime
            .lookup(service, first)
            .ok_or("compiled operation absent")?
            .kind()
            .as_str(),
        kind
    );
    Ok(bytes)
}

fn endpoint(service: &str) -> TestResult<endpoints::VerifiedEndpoint> {
    let url = format!("https://{service}.test");
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":service,"signingRegion":"us-east-1"}]});
    let rules = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},
        "rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":url,"properties":properties}}]});
    let cases: Vec<endpoints::Case> =
        serde_json::from_value(json!([{"params":{"Region":"us-east-1"},
        "expect":{"endpoint":{"url":url,"properties":properties}}}]))?;
    endpoints::RuleSet::parse(Path::new("lp-fixture-endpoint.json"), &rules)?
        .run_cases(&cases)?
        .verified_endpoint(Some(service))
        .map_err(|error| format!("fixture endpoint failed: {error:?}").into())
}

pub(crate) fn rows(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    response: serde_json::Value,
) -> TestResult<Vec<Record>> {
    rows_with_request(catalog, plan, serde_json::json!({}), response)
}

pub(crate) fn rows_with_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    request: serde_json::Value,
    response: serde_json::Value,
) -> TestResult<Vec<Record>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(invoke_rows(catalog, plan, request, response))
}

pub(crate) async fn invoke_rows(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    request: serde_json::Value,
    response: serde_json::Value,
) -> TestResult<Vec<Record>> {
    use crate::sdk_test_support::{ReplayResponse, SdkReplay, invoke, record_from_json};
    use inventory_core::catalog::runtime::RuntimeProtocol;
    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RestJson1 => "application/json",
        _ => return Err("unsupported SDK fixture protocol".into()),
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    let mut replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        serde_json::to_vec(&response)?,
    )])
    .await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let fields = crate::sdk_test_support::production_fields()?;
    let input = record_from_json(&fields, &request)?;
    let page = invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        crate::sdk_test_support::value_from_record(&input)?,
    )
    .await?;
    let captured = replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or("SDK fixture request absent")?;
    if captured.body.is_empty() {
        if !request.as_object().is_some_and(serde_json::Map::is_empty)
            && captured.method != http::Method::GET
        {
            return Err("SDK omitted a non-empty request body".into());
        }
    } else {
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&captured.body)?,
            request
        );
    }
    Ok(item_records(&page.record, plan.items())?)
}

pub(super) fn key(plan: &CallablePlan<'_>, row: &Record, region: &str) -> TestResult<ResourceKey> {
    let account = AccountId::parse("123456789012")?;
    let request_region = RegionId::parse(region)?;
    let id = resource_id(
        row,
        plan.identity(),
        Some(IdentityContext {
            account: &account,
            region: &request_region,
        }),
    )?;
    Ok(ResourceKey {
        account,
        region: Region::Regional(request_region),
        kind: plan.kind().clone(),
        id,
    })
}

pub(super) fn discovered_input(plan: &CallablePlan<'_>, parent: &Record) -> TestResult<Record> {
    let binding = plan.bindings().first().ok_or("detail binding absent")?;
    let BindingSource::Operation { path, .. } = &binding.source else {
        return Err("detail must bind discovered parent output".into());
    };
    let value = path_value(parent.root(), path)?
        .ok_or("discovered ARN absent")?
        .to_value()?;
    let base = Record::encode(&inventory_core::record::Value::Map(BTreeMap::new()))?;
    Ok(crate::input::merge_input(
        &base,
        &[crate::input::InputField {
            path: binding.path.clone(),
            value,
        }],
    )?)
}

#[tracing::instrument(skip_all)]
async fn persist_snapshot(
    store: &PgStore,
    plan: &CallablePlan<'_>,
    input: &Record,
    row: Record,
    sweep: &str,
    at: i64,
) -> TestResult {
    let owner = key(plan, &row, "us-east-1")?;
    let tags = plan
        .tags()
        .map(|item_plan| tag_observation(&row, &owner, item_plan))
        .transpose()?
        .into_iter()
        .collect();
    let observation = Observation::new(owner.clone(), row, &Exclusions::none(), None)?;
    let parent = crate::input::requires_parent(plan).then_some(owner.clone());
    let scope = ScopeKey::new(
        owner.account.clone(),
        owner.region.clone(),
        ServiceId::parse(plan.service_name())?,
        OperationId::parse(plan.operation_name())?,
        parent,
    )?;
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    store
        .seed_works(&[WorkSpec::new(
            owned_sweep.clone(),
            scope,
            None,
            input.clone().into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&owned_sweep, at.saturating_sub(1), 100)
        .await?
        .ok_or("detail lease absent")?;
    store
        .commit_page(PageCommit {
            lease,
            observations: vec![observation],
            edges: vec![],
            unresolved: vec![],
            tags,
            next_token: None,
            continuation_digest: None,
            children: vec![],
            done: true,
            observed_at_ms: at,
        })
        .await?;
    Ok(())
}

#[tracing::instrument(skip_all)]
async fn durable_snapshot(database: &TestDatabase) -> TestResult<(i64, Option<String>)> {
    let pool = crate::test_store::reader(database).await?;
    let state = sqlx::query_as("SELECT (SELECT COUNT(*) FROM resources),(SELECT string_agg(tag_key || '=' || tag_value, ',' ORDER BY tag_key) FROM tags)")
        .fetch_one(&pool).await?;
    pool.close().await;
    Ok(state)
}

#[tracing::instrument(skip_all)]
pub(super) async fn assert_snapshot(
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    database: &TestDatabase,
    plan: &CallablePlan<'_>,
    input: &Record,
    request: serde_json::Value,
    snapshot: (&str, i64, serde_json::Value, Option<&str>),
) -> TestResult {
    let (sweep, at, response, expected) = snapshot;
    let row = invoke_rows(catalog, plan, request, response)
        .await?
        .into_iter()
        .next()
        .ok_or("detail row absent")?;
    persist_snapshot(store, plan, input, row, sweep, at).await?;
    assert_eq!(
        durable_snapshot(database).await?,
        (1, expected.map(str::to_owned))
    );
    Ok(())
}

#[tracing::instrument(skip_all)]
pub(super) async fn listed_store(
    bytes: &[u8],
    runtime: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    summary: Record,
) -> TestResult<(TestDatabase, PgStore)> {
    let registry = SchemaRegistry::new(bytes, runtime.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let input = crate::input::root_bindings(plan, None, None)?;
    persist_snapshot(&store, plan, &input, summary, "license-summary", 1).await?;
    Ok((database, store))
}
