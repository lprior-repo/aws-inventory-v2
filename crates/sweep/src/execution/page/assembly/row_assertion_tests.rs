use super::*;
use crate::consumer_fixture as fixture;
use crate::execution::page::preparation;
use crate::sdk_test_support::{ReplayResponse, SdkReplay};
use fixture::TestResult;
use inventory_core::{
    inventory::{Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId},
    record::{Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::collections::BTreeMap;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_owned_prefix_then_hostile_filtered_row_after_chunk_boundary_when_prepared_then_assertion_aborts_page_and_reopen_has_no_prefix_or_cursor()
-> TestResult {
    let compiled = fixture::compile(
        "cognito-identity-provider",
        "2016-04-18",
        &["ListUserPools", "ListResourceServers"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("cognito-identity-provider", "ListResourceServers")
        .ok_or("resource server plan absent")?;
    let field = compiled
        .fields
        .id("UserPoolId")
        .ok_or("modeled pool field absent")?;
    let page = PageFixture::new(&catalog, plan, field).await?;
    let home = RegionId::parse("us-east-1")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        hostile_response()?,
    )])
    .await?;
    let resources = crate::execution::test_transport::Resources::with_endpoint(
        home.as_str(),
        replay.endpoint(),
        replay.ca_pem(),
    )
    .await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &page.store, &progress)?;
    let prepared =
        preparation::prepare(&context, &page.lease, plan, &cursor::Cursor::default()).await?;
    let (response, _) = prepared
        .send(&context, plan, prepared.schedule(&context, plan))
        .await?;
    let summary = super::super::commit_response(
        &context,
        page.lease,
        false,
        super::super::PageSetup {
            plan,
            cursor: cursor::Cursor::default(),
            ancestry: DiscoveryContext::empty(),
        },
        response,
        PageRequest {
            record: page.request,
            region: home,
        },
    )
    .await?;
    assert_eq!(summary.summary.outcomes.failed, 1);
    assert_eq!(summary.summary.rows, 0);
    assert_eq!(summary.summary.resource_writes, 0);
    assert!(summary.next.is_none());
    drop(context);
    assert_durable_failure(&catalog, page.store, &page.database, &page.sweep).await?;
    page.database.finish().await?;
    Ok(())
}

struct PageFixture {
    database: TestDatabase,
    store: PgStore,
    sweep: SweepId,
    lease: inventory_engine::inventory::WorkLease,
    request: Record,
}

impl PageFixture {
    async fn new(
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        field: inventory_core::record::FieldId,
    ) -> TestResult<Self> {
        let request = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            Value::Text("us-east-1_Parent".to_owned()),
        )])))?;
        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(RegionId::parse("us-east-1")?),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            Some(ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::Regional(RegionId::parse("us-east-1")?),
                kind: Kind::parse("AWS::Cognito::UserPool")?,
                id: ResourceId::parse("us-east-1_Parent")?,
            }),
        )?;
        let admin = admin_url()?;
        let database = TestDatabase::create(&admin).await?;
        let store = PgStore::create(
            &DatabaseUrl::parse(database.url())?,
            SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?,
            PgWriteConfig::default(),
        )
        .await?;
        let sweep = SweepId::new("late-hostile-row".to_owned())?;
        store
            .seed_works(&[WorkSpec::new(
                sweep.clone(),
                scope,
                None,
                request.clone().into_bytes(),
            )?])
            .await?;
        let lease = store
            .claim(&sweep, crate::execution::now_ms()?, 3_600_000)
            .await?
            .ok_or("lease absent")?;
        Ok(Self {
            database,
            store,
            sweep,
            lease,
            request,
        })
    }
}

fn hostile_response() -> TestResult<Vec<u8>> {
    let count = ROWS_PER_CHECKPOINT
        .checked_add(1)
        .ok_or("row count overflow")?;
    let mut rows = Vec::with_capacity(count + 1);
    for ordinal in 0..count {
        rows.push(serde_json::json!({
            "UserPoolId": "us-east-1_Parent",
            "Identifier": format!("owned-{ordinal}"),
            "Name": "customer owned",
        }));
    }
    rows.push(serde_json::json!({
        "UserPoolId": "us-east-1_Unrelated",
        "Identifier": "provider",
        "ManagedBy": "COGNITO",
    }));
    Ok(serde_json::to_vec(&serde_json::json!({
        "ResourceServers": rows,
        "NextToken": "must-not-commit",
    }))?)
}

async fn assert_durable_failure(
    catalog: &RuntimeCatalog<'_>,
    store: PgStore,
    database: &TestDatabase,
    sweep: &SweepId,
) -> TestResult {
    let before = store.sweep_summary(sweep).await?;
    assert_eq!(before.resources_observed, 0);
    assert_eq!(before.complete_scopes, 0);
    assert_eq!(before.failed_scopes, 1);
    assert_eq!(before.work_pending, 0);
    store.close().await;
    let reopened = crate::test_store::open_with_catalog(database, catalog.raw_bytes()).await?;
    assert_eq!(reopened.sweep_summary(sweep).await?, before);
    let later = crate::execution::now_ms()?
        .checked_add(3_600_001)
        .ok_or("clock overflow")?;
    let restored = reopened.claim(sweep, later, 3_600_000).await?;
    assert!(
        restored.is_none(),
        "failed page queued its continuation cursor"
    );
    reopened.close().await;
    Ok(())
}
