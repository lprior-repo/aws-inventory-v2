use super::TestResult;
use crate::postgres_page::{pages, postgres_support::branch_registry};
use inventory_core::{
    catalog::runtime::ContextProjectionPlan,
    inventory::{
        AccountId, DiscoveryContext, DiscoveryFrame, OperationId, ScopeKey, ServiceId, Tag,
        TagCoverage, TagObservation,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, InventoryStore, MemorySweep, MemorySweepLimits, MemoryTrace, PgStore,
    PgWriteConfig, SchemaRegistry, StageLimits, SweepId, WorkSpec, decode_scope_key,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;
use std::{collections::BTreeMap, num::NonZeroUsize};
use tokio_util::sync::CancellationToken;

const ID: &str = "shared-populated-shadow-resource";
const EMPTY_AFTER_FAILURE: &str = "SELECT count(*) FROM inventory.sweeps
     UNION ALL SELECT count(*) FROM inventory.work_queue
     UNION ALL SELECT count(*) FROM inventory.scope_outcomes
     UNION ALL SELECT count(*) FROM inventory.resources
     UNION ALL SELECT count(*) FROM inventory.tags
     UNION ALL SELECT count(*) FROM inventory.tag_observations
     UNION ALL SELECT count(*) FROM inventory.resource_scopes
     UNION ALL SELECT count(*) FROM inventory.resource_facets
     UNION ALL SELECT count(*) FROM inventory.projection_outbox
     UNION ALL SELECT count(*) FROM inventory.work_tokens";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn populated_shadow_preserves_order_and_rolls_back_late_failure() -> TestResult {
    for reverse in [false, true] {
        let database = TestDatabase::create(&admin_url()?).await?;
        let url = DatabaseUrl::parse(database.url())?;
        let schema = branch_registry()?;
        let store = PgStore::create(&url, schema.clone(), PgWriteConfig::default()).await?;
        let reader = PgPool::connect(database.url()).await?;
        let result = check_publication(&store, &schema, &reader, reverse).await;
        store.close().await;
        reader.close().await;
        database.finish().await?;
        result?;
    }
    Ok(())
}

async fn check_publication(
    store: &PgStore,
    schema: &SchemaRegistry,
    reader: &PgPool,
    reverse: bool,
) -> TestResult {
    let (trace, _, _) = stage(schema, reverse).await?;
    sqlx::query(
        "ALTER TABLE inventory.scope_outcomes ADD CONSTRAINT reject_second_populated CHECK (observed_at <> 1001)",
    ).execute(reader).await?;
    let Err(error) = store.publish_memory_shadow(trace).await else {
        return Err("both pages survived a rejected final outcome".into());
    };
    assert!(error.to_string().contains("reject_second_populated"));
    let clean: Vec<i64> = sqlx::query_scalar(EMPTY_AFTER_FAILURE)
        .fetch_all(reader)
        .await?;
    assert_eq!(clean, [0; 10]);

    sqlx::query("ALTER TABLE inventory.scope_outcomes DROP CONSTRAINT reject_second_populated")
        .execute(reader)
        .await?;
    let (resolved_trace, scopes, last) = stage(schema, reverse).await?;
    let stats = store.publish_memory_shadow(resolved_trace).await?;
    assert_eq!((stats.resources_inserted, stats.resources_deleted), (1, 0));
    check_output(reader, scopes, last).await
}

async fn check_output(reader: &PgPool, scopes: [(ScopeKey, i64); 2], last: &str) -> TestResult {
    let actual: Vec<(Vec<u8>, i64, String)> = sqlx::query_as(
        "SELECT scope_key,observed_at,outcome FROM inventory.scope_outcomes ORDER BY observed_at",
    )
    .fetch_all(reader)
    .await?;
    assert_eq!(actual.len(), 2);
    assert!(actual.iter().all(|(_, _, outcome)| outcome == "complete"));
    assert_eq!(
        actual.iter().map(|(_, at, _)| *at).collect::<Vec<_>>(),
        [1000, 1001]
    );
    let published = actual
        .iter()
        .map(|(key, at, _)| decode_scope_key(key).map(|item_key| (item_key, *at)))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(published, scopes);
    let matched: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT r.id,t.tag_value,s.last_seen FROM inventory.resources r
         JOIN inventory.tags t USING(account,region,kind,id)
         JOIN inventory.resource_scopes s USING(account,region,kind,id) WHERE t.tag_key='Owner'",
    )
    .fetch_all(reader)
    .await?;
    assert_eq!(matched, [(ID.to_owned(), last.to_owned(), 1001)]);
    let completed: (i64,i64,i64,i64,i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps WHERE completed=1 AND ended_at=1001),
         (SELECT count(*) FROM inventory.work_queue WHERE state=2 AND generation=1 AND token IS NULL),
         (SELECT count(*) FROM inventory.resource_facets),
         (SELECT count(*) FROM inventory.projection_outbox WHERE NOT deleted AND NOT full_rebuild),
         (SELECT count(*) FROM inventory.tag_observations WHERE coverage='complete' AND observed_at=1001)",
    ).fetch_one(reader).await?;
    assert_eq!(completed, (1, 2, 1, 1, 1));
    Ok(())
}

async fn stage(
    schema: &SchemaRegistry,
    reverse: bool,
) -> TestResult<(MemoryTrace, [(ScopeKey, i64); 2], &'static str)> {
    let resource = pages::key(ID)?;
    let sweep = SweepId::new("populated-shadow-order".to_owned())?;
    let item_limit = NonZeroUsize::new(2).ok_or("zero scope limit")?;
    let byte_limit = NonZeroUsize::new(64 * 1024).ok_or("zero byte limit")?;
    let memory = MemorySweep::new(
        resource.account.clone(),
        schema.clone(),
        MemorySweepLimits {
            queue_scopes: item_limit,
            queue_tokens: item_limit,
            queue_bytes: byte_limit,
            stage: StageLimits {
                items: item_limit,
                payload_bytes: byte_limit,
            },
            seed_items: item_limit,
            seed_bytes: byte_limit,
        },
        CancellationToken::new(),
    );
    memory
        .create_sweep_manifest(&sweep, &resource.account)
        .await?;
    let a = work(&sweep, &resource.account, "left")?;
    let b = work(&sweep, &resource.account, "right")?;
    assert_ne!(a.scope(), b.scope());
    memory.seed_works(&[a.clone(), b.clone()]).await?;
    let mut leases = memory.claim_batch(&sweep, 1000, 60_000, 2).await?;
    let order = if reverse {
        [(&b, "right", 1000), (&a, "left", 1001)]
    } else {
        [(&a, "left", 1000), (&b, "right", 1001)]
    };
    let scopes = order.map(|(work, _, at)| (work.scope().clone(), at));
    let mut last = "";
    for (work, name, at) in order {
        let position = leases
            .iter()
            .position(|lease| lease.scope() == work.scope())
            .ok_or("scope absent from exact lease set")?;
        let lease = leases.swap_remove(position);
        let mut page = pages::terminal_page(
            lease,
            vec![pages::observation(ID, [], Exclusions::none())?],
            at,
        );
        page.tags.push(TagObservation::new(
            resource.clone(),
            TagCoverage::Complete,
            vec![Tag::new("Owner", name)?],
        )?);
        let _ = memory.commit_page(page).await?;
        last = name;
    }
    Ok((memory.freeze()?, scopes, last))
}

fn work(sweep: &SweepId, account: &AccountId, name: &str) -> TestResult<WorkSpec> {
    let service = ServiceId::parse("example")?;
    let operation = OperationId::parse("ListThings0")?;
    let region = pages::key(ID)?.region;
    let f = FieldId::new(4)?;
    let selected = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(f),
        Value::Text(name.to_owned()),
    )])))?;
    let blank = Record::encode(&Value::Map(BTreeMap::new()))?;
    let plan = ContextProjectionPlan {
        selected: vec![vec![f].into_boxed_slice()].into_boxed_slice(),
        ..ContextProjectionPlan::default()
    };
    let frame = DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: service.clone(),
            operation: operation.clone(),
            ordinal: 0,
            branch: Some("ACCOUNT"),
        },
        &plan,
        &selected,
        &blank,
        &blank,
    )?;
    let context = DiscoveryContext::empty().push(frame)?;
    let scope = ScopeKey::new(account.clone(), region, service, operation, None)?
        .with_branch("ACCOUNT".to_owned())?
        .with_context(context.discriminator()?);
    Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?.with_context(context.encode()?)?)
}
