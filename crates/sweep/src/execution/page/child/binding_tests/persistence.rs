use super::*;
mod projection;
use crate::execution::{
    draining,
    page::{PageRequest, assembly, cursor, preparation},
};
use inventory_core::record::{KeyRef, ValueRef};
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, WorkLease};
use inventory_harness::postgres::TestDatabase;
pub(super) use projection::{Edge, Resource, assert_state, key, unbranched_source};
use std::collections::BTreeSet;

async fn seed(
    store: &PgStore,
    catalog: &RuntimeCatalog<'_>,
    sweep: &SweepId,
    reverse: bool,
) -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let region = RegionId::parse("us-west-2")?;
    let mut work = Vec::new();
    for plan in catalog.plans() {
        draining::append_plan_work(
            &account,
            &region,
            sweep,
            plan,
            &[Region::Regional(region.clone())],
            &mut work,
        )?;
    }
    if reverse {
        work.reverse();
    }
    store.seed_works(&work).await?;
    Ok(())
}

pub(super) fn build_page_request(
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
) -> TestResult<PageRequest> {
    let home = RegionId::parse("us-east-1")?;
    let region =
        routing::request_region(plan, lease.scope().region(), &home, lease.scope().branch())?;
    let base = Record::from_bytes(lease.bindings().to_vec())?;
    let mut fields = cursor::Cursor::decode(lease.token())?.request_fields(plan.pagination())?;
    if let Some(size) = plan.pagination().page_size.as_ref() {
        fields.push(input::InputField {
            path: size.path.clone(),
            value: size.value(),
        });
    }
    Ok(PageRequest {
        record: input::merge_input(&base, &fields)?,
        region,
    })
}

pub(super) async fn wire(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    request: &PageRequest,
) -> TestResult<http::Request<bytes::Bytes>> {
    let replay =
        crate::sdk_test_support::SdkReplay::new([crate::sdk_test_support::ReplayResponse::new(
            http::StatusCode::OK,
            http::HeaderMap::new(),
            bytes::Bytes::new(),
        )])
        .await?;
    let context = replay.context(request.region.as_str()).await?;
    crate::sdk_test_support::invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        crate::sdk_test_support::value_from_record(&request.record)?,
    )
    .await?;
    let mut requests = replay.captured_requests()?.into_iter();
    let captured = requests
        .next()
        .ok_or("SDK issued no binding test request")?;
    if requests.next().is_some() {
        return Err("SDK retried the binding test request".into());
    }
    let mut wire = http::Request::new(captured.body);
    *wire.method_mut() = captured.method;
    *wire.uri_mut() = captured.uri;
    *wire.headers_mut() = captured.headers;
    Ok(wire)
}
fn request_payload(request: &PageRequest) -> TestResult<Json> {
    let fields = crate::sdk_test_support::production_fields()?;
    binding_json(ValueRef::Map(request.record.root()), &fields)
}

fn binding_json(value: ValueRef<'_>, fields: &catalog_tool::smithy::Registry) -> TestResult<Json> {
    match value {
        ValueRef::Text(text_value) => Ok(json!(text_value)),
        ValueRef::Int(int_value) => Ok(json!(int_value)),
        ValueRef::Bool(bool_value) => Ok(json!(bool_value)),
        ValueRef::Float(float_value) => Ok(json!(float_value.to_f64())),
        ValueRef::List(values) => Ok(Json::Array(
            values
                .try_iter()?
                .map(|item_value| binding_json(item_value?, fields))
                .collect::<TestResult<_>>()?,
        )),
        ValueRef::Map(values) => Ok(Json::Object(
            values
                .try_iter()?
                .map(|entry| {
                    let (key, resolved_value) = entry?;
                    let name = match key {
                        KeyRef::Field(id) => {
                            fields.name(id).ok_or("unknown request field")?.to_owned()
                        }
                        KeyRef::Name(name) => name.to_owned(),
                    };
                    Ok((name, binding_json(resolved_value, fields)?))
                })
                .collect::<TestResult<_>>()?,
        )),
        ValueRef::Null | ValueRef::Bytes(_) | ValueRef::Time(_) => {
            Err("unsupported value in synthetic binding request".into())
        }
    }
}

fn response(
    plan: &CallablePlan<'_>,
    wire: &Json,
    requests: &mut BTreeSet<(String, String)>,
) -> TestResult<Json> {
    assert_eq!(wire.get("Regions"), Some(&json!(["us-west-2"])));
    let is_child = plan.operation_name() == "ListChildren";
    let has_next_token = wire.get("NextToken").is_some();
    let expected_fields = match (is_child, has_next_token) {
        (false, false) => 2,
        (false, true) | (true, false) => 3,
        (true, true) => 4,
    };
    assert_eq!(
        wire.as_object()
            .ok_or("SDK request body is not an object")?
            .len(),
        expected_fields
    );
    let organization = wire
        .get("OrganizationId")
        .and_then(Json::as_str)
        .ok_or("organization absent")?;
    let index = organization
        .strip_prefix("org-")
        .ok_or("wrong organization")?;
    if plan.operation_name() != "ListChildren" {
        assert_eq!(plan.operation_name(), format!("ListParents{index}"));
        return Ok(if wire.get("NextToken").is_none() {
            json!({"Items":[],"NextToken":"parents-next"})
        } else {
            assert_eq!(wire.get("NextToken"), Some(&json!("parents-next")));
            json!({"Items":[{"Id":format!("parent-{index}")}]})
        });
    }
    let entity = wire
        .get("EntityId")
        .and_then(Json::as_str)
        .ok_or("entity absent")?;
    assert_eq!(entity, format!("parent-{index}"));
    requests.insert((organization.to_owned(), entity.to_owned()));
    Ok(if wire.get("NextToken").is_none() {
        json!({"Items":[{"Id":format!("child-{index}-first")}],"NextToken":"children-next"})
    } else {
        assert_eq!(wire.get("NextToken"), Some(&json!("children-next")));
        json!({"Items":[{"Id":format!("child-{index}-second")} ]})
    })
}

pub(super) async fn apply(
    store: &PgStore,
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    lease: WorkLease,
    request: &PageRequest,
    body: Json,
) -> TestResult {
    let fields = crate::sdk_test_support::production_fields()?;
    let response = crate::call::DecodedResponse {
        http_version: None,
        record: crate::sdk_test_support::record_from_json(&fields, &body)?,
        headers: http::HeaderMap::new(),
    };
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let consumers = ConsumerIndex::build(catalog)?;
    let executor = inventory_engine::limiter::ApiExecutor::new(Default::default())?;
    let context = assembly::Context {
        catalog,
        account: &account,
        home: &home,
        consumers: &consumers,
        executor: &executor,
        max_pages: 10,
    };
    let ancestry = preparation::ancestry(lease.context(), lease.scope().context())?;
    let cursor = cursor::Cursor::decode(lease.token())?;
    let parts =
        assembly::prepare(&context, &lease, plan, cursor, response, request, &ancestry).await?;
    let done = parts.next.is_none();
    let continuation_digest = parts
        .next
        .as_ref()
        .and_then(|advance| advance.continuation_digest);
    store
        .commit_page(PageCommit {
            lease,
            observations: parts.observations,
            children: parts.children,
            unresolved: parts.references,
            tags: parts.tags,
            edges: Vec::new(),
            next_token: parts.next.map(|advance| advance.cursor.into_bytes()),
            continuation_digest,
            done,
            observed_at_ms: 1001,
        })
        .await?;
    Ok(())
}

async fn run(
    database: &TestDatabase,
    catalog: &RuntimeCatalog<'_>,
    sweep: &SweepId,
) -> TestResult<BTreeSet<(String, String)>> {
    let mut requests = BTreeSet::new();
    for _ in 0..catalog.plans().len().saturating_sub(1).saturating_mul(4) {
        let store = crate::test_store::open_with_catalog(database, catalog.raw_bytes()).await?;
        let lease = store
            .claim(sweep, 1001, 10000)
            .await?
            .ok_or("expected page absent after restart")?;
        let plan = catalog
            .lookup("bindings", lease.scope().operation().as_str())
            .ok_or("leased plan absent")?;
        let request = build_page_request(plan, &lease)?;
        let payload = request_payload(&request)?;
        let body = response(plan, &payload, &mut requests)?;
        apply(&store, catalog, plan, lease, &request, body).await?;
    }
    let store = crate::test_store::open_with_catalog(database, catalog.raw_bytes()).await?;
    assert!(
        store.claim(sweep, 1001, 10000).await?.is_none(),
        "duplicate or Cartesian child work remained"
    );
    Ok(requests)
}

async fn saved(database: &TestDatabase) -> TestResult<Vec<(String, String, Vec<u8>)>> {
    let reader = crate::test_store::reader(database).await?;
    let rows =
        sqlx::query_as("SELECT kind,id,record FROM inventory.resource_facets ORDER BY kind,id")
            .fetch_all(&reader)
            .await?;
    Ok(rows)
}

pub(super) async fn synthetic(count: usize) -> TestResult {
    let bytes = synthetic::compiled(count, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let first = SweepId::new("alternatives-first".to_owned())?;
    seed(&store, &catalog, &first, false).await?;
    drop(store);
    let expected = (0..count)
        .map(|index| (format!("org-{index}"), format!("parent-{index}")))
        .collect::<BTreeSet<_>>();
    assert_eq!(run(&database, &catalog, &first).await?, expected);
    let resources = (0..count)
        .flat_map(|index| {
            [
                key(
                    "us-west-2",
                    "AWS::ApiOnly::BindingParent",
                    &format!("parent-{index}"),
                ),
                key(
                    "us-west-2",
                    "AWS::ApiOnly::BindingChild",
                    &format!("child-{index}-first"),
                ),
                key(
                    "us-west-2",
                    "AWS::ApiOnly::BindingChild",
                    &format!("child-{index}-second"),
                ),
            ]
        })
        .collect::<BTreeSet<_>>();
    let edges = (0..count)
        .flat_map(|index| {
            ["first", "second"].map(move |suffix| {
                (
                    key(
                        "us-west-2",
                        "AWS::ApiOnly::BindingChild",
                        &format!("child-{index}-{suffix}"),
                    ),
                    "IN_PARENT".to_owned(),
                    key(
                        "us-west-2",
                        "AWS::ApiOnly::BindingParent",
                        &format!("parent-{index}"),
                    ),
                )
            })
        })
        .collect::<BTreeSet<_>>();
    assert_state(&database, &catalog, &resources, &edges).await?;
    let original = saved(&database).await?;
    assert_eq!(
        original
            .iter()
            .filter(|(kind, _, _)| kind == "AWS::ApiOnly::BindingParent")
            .count(),
        count
    );
    assert_eq!(
        original
            .iter()
            .filter(|(kind, _, _)| kind == "AWS::ApiOnly::BindingChild")
            .count(),
        count.saturating_mul(2)
    );
    let second = SweepId::new("alternatives-reordered".to_owned())?;
    let resolved_store = crate::test_store::open(&database).await?;
    seed(&resolved_store, &catalog, &second, true).await?;
    drop(resolved_store);
    assert_eq!(run(&database, &catalog, &second).await?, expected);
    assert_eq!(
        saved(&database).await?,
        original,
        "resource keys or records changed with producer order"
    );
    assert_state(&database, &catalog, &resources, &edges).await?;
    Ok(())
}

#[tokio::test]
async fn given_alternative_roots_when_empty_and_child_pages_restart_then_pg_keeps_exact_parent_inputs_and_stable_rows()
-> TestResult {
    synthetic(2).await
}
