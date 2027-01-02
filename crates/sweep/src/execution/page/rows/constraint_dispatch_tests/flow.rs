use super::super::super::{
    PageParts, PageRequest, assembly, consumer_index::ConsumerIndex, cursor, preparation,
};
use super::{cbor, *};
use crate::{
    execution::{draining, now_ms, routing},
    input,
    sdk_test_support::{ReplayResponse, SdkReplay, value_from_record},
};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_engine::inventory::{PgStore, WorkLease};
use inventory_harness::postgres::TestDatabase;

pub(super) fn decode(
    _plan: &CallablePlan<'_>,
    body: serde_json::Value,
) -> TestResult<crate::call::DecodedResponse> {
    let fields = crate::sdk_test_support::production_fields()?;
    Ok(crate::call::DecodedResponse {
        http_version: None,
        record: crate::sdk_test_support::record_from_json(&fields, &body)?,
        headers: http::HeaderMap::new(),
    })
}

async fn constraint_replay(plan: &CallablePlan<'_>) -> TestResult<SdkReplay> {
    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RestJson1 => "application/json",
        RuntimeProtocol::RestXml => "application/xml",
        RuntimeProtocol::AwsQuery => "text/xml",
        RuntimeProtocol::RpcV2Cbor => "application/cbor",
        RuntimeProtocol::Ec2Query => return Err("unsupported SDK replay protocol".into()),
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    let body = match plan.protocol() {
        RuntimeProtocol::RpcV2Cbor => bytes::Bytes::from_static(&[0xa0]),
        RuntimeProtocol::AwsJson10
        | RuntimeProtocol::AwsJson11
        | RuntimeProtocol::AwsQuery
        | RuntimeProtocol::Ec2Query
        | RuntimeProtocol::RestJson1
        | RuntimeProtocol::RestXml => bytes::Bytes::from_static(b"{}"),
    };
    Ok(SdkReplay::new([ReplayResponse::new(http::StatusCode::OK, headers, body)]).await?)
}

async fn wire_request(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
) -> TestResult<(PageRequest, serde_json::Value)> {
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
    let request = PageRequest {
        record: input::merge_input(&base, &fields)?,
        region,
    };
    let replay = constraint_replay(plan).await?;
    let context = replay.context(request.region.as_str()).await?;
    crate::sdk_test_support::invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(&request.record)?,
    )
    .await?;
    let mut requests = replay.captured_requests()?.into_iter();
    let captured = requests.next().ok_or("SDK issued no constraint request")?;
    if requests.next().is_some() {
        return Err("SDK retried the constraint request".into());
    }
    let wire = match plan.protocol() {
        RuntimeProtocol::RpcV2Cbor if captured.body.is_empty() => serde_json::json!({}),
        RuntimeProtocol::RpcV2Cbor => cbor::to_json(&captured.body)?,
        RuntimeProtocol::AwsJson10
        | RuntimeProtocol::AwsJson11
        | RuntimeProtocol::AwsQuery
        | RuntimeProtocol::Ec2Query
        | RuntimeProtocol::RestJson1
        | RuntimeProtocol::RestXml => serde_json::from_slice(&captured.body)?,
    };
    Ok((request, wire))
}

pub(super) async fn prepare(
    catalog: &RuntimeCatalog<'_>,
    lease: &WorkLease,
    body: serde_json::Value,
) -> TestResult<PageParts> {
    let plan = catalog
        .lookup(
            lease.scope().service().as_str(),
            lease.scope().operation().as_str(),
        )
        .ok_or("claimed production plan absent")?;
    let (request, wire) = wire_request(catalog, plan, lease).await?;

    let ancestry = preparation::ancestry(lease.context(), lease.scope().context())?;
    if plan.operation_name() == OPERATION {
        assert_eq!(
            wire.get("PortfolioId").and_then(serde_json::Value::as_str),
            Some(PORTFOLIO)
        );
        assert!(
            wire.get("Type").is_none(),
            "one native call must contain all constraint types"
        );
        assert!(
            !lease.context().is_empty(),
            "constraint lease lost root discovery ancestry"
        );
        assert_eq!(Some(ancestry.discriminator()?), lease.scope().context());
        assert!(
            lease.scope().parent().is_some(),
            "constraint lease lost portfolio parent"
        );
    } else {
        assert_eq!(plan.operation_name(), "ListPortfolios");
        assert!(
            wire.get("PortfolioId").is_none(),
            "root request inherited synthetic child bindings"
        );
        assert!(lease.scope().parent().is_none());
    }
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let consumers = ConsumerIndex::build(catalog)?;
    let executor = inventory_engine::limiter::ApiExecutor::new(Default::default())?;
    let context = assembly::Context {
        catalog,
        account: &account,
        home: &home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let fields = crate::sdk_test_support::production_fields()?;
    let response = crate::call::DecodedResponse {
        http_version: None,
        record: crate::sdk_test_support::record_from_json(&fields, &body)?,
        headers: http::HeaderMap::new(),
    };
    Ok(assembly::prepare(
        assembly::PageSource {
            context: &context,
            lease,
            plan,
            request: &request,
            ancestry: &ancestry,
        },
        cursor::Cursor::decode(lease.token())?,
        response,
    )
    .await?)
}

pub(super) async fn commit(store: &PgStore, lease: WorkLease, parts: PageParts) -> TestResult {
    let done = parts.next.is_none();
    let continuation_digest = parts
        .next
        .as_ref()
        .and_then(|advance| advance.continuation_digest);
    store
        .commit_page(PageCommit {
            lease,
            observations: parts.observations,
            unresolved: parts.references,
            edges: Vec::new(),
            tags: parts.tags,
            children: parts.children,
            next_token: parts.next.map(|advance| advance.cursor.into_bytes()),
            continuation_digest,
            done,
            observed_at_ms: now_ms()?,
        })
        .await?;
    Ok(())
}

pub(super) async fn reopen(
    store: PgStore,
    database: &TestDatabase,
    catalog: &RuntimeCatalog<'_>,
) -> TestResult<PgStore> {
    drop(store);
    crate::test_store::open_with_catalog(database, catalog.raw_bytes()).await
}

pub(super) async fn rooted(
    catalog: &RuntimeCatalog<'_>,
) -> TestResult<(TestDatabase, PgStore, WorkLease)> {
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("native-constraint-discovery".to_owned())?;
    let mut work = Vec::new();
    for plan in catalog.plans() {
        draining::append_plan_work(
            &draining::RootScopeInput {
                account: &account,
                home: &home,
                sweep: &sweep,
                regions: &[Region::Regional(home.clone())],
            },
            plan,
            &mut work,
        )?;
    }
    assert_eq!(
        work.len(),
        1,
        "constraint child must not be seeded as a parentless root"
    );
    assert_eq!(
        work.first()
            .ok_or("root absent")?
            .scope()
            .operation()
            .as_str(),
        "ListPortfolios"
    );
    store.seed_works(&work).await?;
    let lease = store
        .claim(&sweep, now_ms()?, 3_600_000)
        .await?
        .ok_or("root lease absent")?;
    let parts = prepare(
        catalog,
        &lease,
        json!({"PortfolioDetails":[{"Id":PORTFOLIO,"ARN":PORTFOLIO_ARN}]}),
    )
    .await?;
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        parts
            .observations
            .first()
            .ok_or("portfolio absent")?
            .key()
            .id
            .as_str(),
        PORTFOLIO_ARN
    );
    assert_eq!(
        parts.children.len(),
        1,
        "root must discover exactly one native constraint operation"
    );
    assert_eq!(
        parts
            .children
            .first()
            .ok_or("child absent")?
            .scope()
            .operation()
            .as_str(),
        OPERATION
    );
    commit(&store, lease, parts).await?;
    let resolved_store = reopen(store, &database, catalog).await?;
    let next_lease = resolved_store
        .claim(&sweep, now_ms()?, 3_600_000)
        .await?
        .ok_or("discovered constraint lease absent")?;
    assert_eq!(next_lease.scope().operation().as_str(), OPERATION);
    assert_eq!(
        next_lease
            .scope()
            .parent()
            .ok_or("discovered portfolio parent absent")?
            .id
            .as_str(),
        PORTFOLIO_ARN
    );
    Ok((database, resolved_store, next_lease))
}

pub(super) async fn reader(database: &TestDatabase) -> TestResult<sqlx::PgPool> {
    crate::test_store::reader(database).await
}
