#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::postgres_page::pages;
mod postgres_support;

use futures_util::FutureExt;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionAck, ProjectionDelivery, ProjectionError,
    ProjectionSnapshotRead, ProjectionStore, StoreError, run_projection,
};
use inventory_graph::falkor::FalkorDb;
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;

const CAPACITY_ERROR: &str = "PostgreSQL projection requires at least two pool connections";
const OUTBOX_CAPACITY: i64 = 100_000;

async fn with_store(
    connections: u32,
    check: impl AsyncFn(&PgStore, &PgPool) -> TestResult,
) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::new(connections)?).await?;
    let result = check(&store, &pool).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

#[tokio::test]
async fn single_connection_store_rejects_projection_run_without_losing_pending_work() -> TestResult
{
    with_store(1, async |store, _pool| {
        store.request_graph_rebuild().await?;
        let before = store.drain_projection(1).await?;
        assert_eq!(before.len(), 1);
        let graph = FalkorDb::connect("redis://127.0.0.1:1", "capacity_contract")?;
        let result = run_projection(store, &graph, 1).await;
        assert!(
            matches!(
                result,
                Err(ProjectionError::Store(StoreError::Invalid(CAPACITY_ERROR)))
            ),
            "expected an admission error, got {result:?}"
        );
        assert_eq!(store.drain_projection(1).await?, before);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn single_connection_delivery_is_rejected_before_waiting_for_the_pool() -> TestResult {
    with_store(1, async |store, _pool| {
        let result = store.acquire_projection_delivery().now_or_never();
        assert!(matches!(
            result,
            Some(Err(StoreError::Invalid(CAPACITY_ERROR)))
        ));
        assert_eq!(store.projection_state().await?.pending, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn minimum_projection_pool_keeps_capacity_for_snapshots_and_acknowledgement() -> TestResult {
    with_store(2, async |store, _pool| {
        store.request_graph_rebuild().await?;
        let delivery = store.acquire_projection_delivery().await?;
        assert!(delivery.generation() > 0);
        let pending = store.drain_projection(1).await?;
        let marker = pending.first().ok_or("missing rebuild marker")?;
        assert!(marker.full_rebuild);
        let mut snapshot = store.begin_projection_snapshot().await?;
        assert!(snapshot.resources(None, 1).await?.is_empty());
        snapshot.finish().await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(marker.revision)?)
                .await?,
            1
        );
        assert_eq!(store.projection_state().await?.pending, 0);
        delivery.release().await?;
        let graph = FalkorDb::connect("redis://127.0.0.1:1", "capacity_contract")?;
        let report = run_projection(store, &graph, 1).await?;
        assert_eq!(report.acknowledged, 0);
        assert_eq!(report.pending, 0);
        assert!(!report.offline);
        assert!(!report.rebuild_incomplete);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rebuild_ack_persists_destination_only_for_the_current_revision() -> TestResult {
    use inventory_engine::inventory::ProjectionIdentity;

    with_store(2, async |store, _pool| {
        let original = ProjectionIdentity {
            endpoint: "redis://127.0.0.1:1".into(),
            graph: "original".into(),
        };
        let destination = ProjectionIdentity {
            endpoint: "redis://127.0.0.1:2".into(),
            graph: "destination".into(),
        };
        store.write_projection_identity(&original).await?;
        store.mark_projection_rebuild_required().await?;
        store.request_graph_rebuild().await?;
        let stale = store.drain_projection(1).await?;
        let inner_stale = stale
            .first()
            .ok_or("missing first rebuild marker")?
            .revision;

        store.request_graph_rebuild().await?;
        let current = store.drain_projection(1).await?;
        let inner_current = current
            .first()
            .ok_or("missing second rebuild marker")?
            .revision;
        assert_ne!(inner_stale, inner_current);
        assert_eq!(
            store
                .ack_projection_rebuild(inner_stale, &destination)
                .await?,
            0
        );
        assert_eq!(
            store.read_projection_identity().await?,
            Some(original.clone())
        );
        assert!(store.projection_state().await?.rebuild_required);

        let invalid = ProjectionIdentity {
            endpoint: "redis://127.0.0.1:2".into(),
            graph: "invalid\nname".into(),
        };
        assert!(
            store
                .ack_projection_rebuild(inner_current, &invalid)
                .await
                .is_err()
        );
        assert_eq!(store.read_projection_identity().await?, Some(original));
        let pending = store.drain_projection(1).await?;
        assert_eq!(pending.len(), 1);
        assert_eq!(
            pending.first().map(|entry| entry.revision),
            Some(inner_current)
        );
        assert!(store.projection_state().await?.rebuild_required);

        assert_eq!(
            store
                .ack_projection_rebuild(inner_current, &destination)
                .await?,
            1
        );
        let status = store.projection_state().await?;
        assert_eq!(status.pending, 0);
        assert!(!status.rebuild_required);
        assert_eq!(store.read_projection_identity().await?, Some(destination));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn missing_malformed_and_detectably_stale_accounting_reconcile_safely() -> TestResult {
    with_store(2, async |store, pool| {
        let initial: Option<Vec<u8>> = sqlx::query_scalar(
            "SELECT value FROM inventory.metadata WHERE key='projection_outbox_pending_count'",
        )
        .fetch_optional(pool)
        .await?;
        assert_eq!(initial, None);
        assert_eq!(store.projection_state().await?.pending, 0);
        assert_accounting(store, pool).await?;

        store.request_graph_rebuild().await?;
        let marker = store.drain_projection(1).await?;
        let revision = marker.first().ok_or("missing rebuild marker")?.revision;
        sqlx::query("DELETE FROM inventory.metadata WHERE key='projection_outbox_pending_count'")
            .execute(pool)
            .await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(revision)?)
                .await?,
            1
        );
        assert_accounting(store, pool).await?;

        store.request_graph_rebuild().await?;
        let resolved_marker = store.drain_projection(1).await?;
        let resolved_revision = resolved_marker.first().ok_or("missing rebuild marker")?.revision;
        sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='projection_outbox_pending_count'")
            .bind([0xff_u8].as_slice())
            .execute(pool)
            .await?;
        assert_eq!(store.projection_state().await?.pending, 1);
        assert_accounting(store, pool).await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(resolved_revision)?)
                .await?,
            1
        );
        assert_accounting(store, pool).await?;

        store.request_graph_rebuild().await?;
        let resolved_marker = store.drain_projection(1).await?;
        let resolved_revision = resolved_marker.first().ok_or("missing rebuild marker")?.revision;
        sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='projection_outbox_pending_count'")
            .bind(b"0".as_slice())
            .execute(pool)
            .await?;
        assert_eq!(store.projection_state().await?.pending, 1);
        assert_accounting(store, pool).await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(resolved_revision)?)
                .await?,
            1
        );
        assert_accounting(store, pool).await?;

        store.request_graph_rebuild().await?;
        sqlx::query("INSERT INTO inventory.projection_outbox(resource_key,revision,deleted,full_rebuild) VALUES($1,nextval('inventory.projection_revision_seq'),false,false)")
            .bind(b"luna-stale-count-row".as_slice())
            .execute(pool)
            .await?;
        sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='projection_outbox_pending_count'")
            .bind(b"1".as_slice())
            .execute(pool)
            .await?;
        assert_eq!(store.projection_state().await?.pending, 2);
        assert_accounting(store, pool).await?;
        store.request_graph_rebuild().await?;
        assert_accounting(store, pool).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn capacity_counts_unique_additions_and_promotes_only_above_the_limit() -> TestResult {
    with_store(2, async |store, pool| {
        commit_resource(store, "initial", "capacity-resource", "v1").await?;
        fill_with_dummies(pool, OUTBOX_CAPACITY - 2).await?;
        assert_eq!(
            store.projection_state().await?.pending,
            u64::try_from(OUTBOX_CAPACITY - 1)?
        );

        commit_resource(store, "duplicate-below-cap", "capacity-resource", "v2").await?;
        assert!(!store.projection_state().await?.rebuild_required);
        assert_eq!(
            store.projection_state().await?.pending,
            u64::try_from(OUTBOX_CAPACITY - 1)?
        );
        assert_accounting(store, pool).await?;

        commit_resource(store, "at-cap", "capacity-boundary", "v1").await?;
        assert!(!store.projection_state().await?.rebuild_required);
        assert_eq!(
            store.projection_state().await?.pending,
            u64::try_from(OUTBOX_CAPACITY)?
        );
        assert_accounting(store, pool).await?;

        commit_resource(store, "duplicate-at-cap", "capacity-resource", "v3").await?;
        assert!(!store.projection_state().await?.rebuild_required);
        assert_eq!(
            store.projection_state().await?.pending,
            u64::try_from(OUTBOX_CAPACITY)?
        );
        assert_accounting(store, pool).await?;

        commit_resource(store, "over-cap", "capacity-overflow", "v1").await?;
        let state = store.projection_state().await?;
        assert!(state.rebuild_required);
        assert_eq!(state.pending, 1);
        let marker = store.drain_projection(1).await?;
        assert!(marker.first().is_some_and(|entry| entry.full_rebuild));
        assert_accounting(store, pool).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_outbox_publication_rolls_back_resource_and_accounting() -> TestResult {
    with_store(2, async |store, pool| {
        let lease = pages::seed(store, "accounting-rollback").await?;
        sqlx::query(
            "ALTER TABLE inventory.projection_outbox ADD CONSTRAINT reject_outbox_accounting CHECK(false)",
        )
        .execute(pool)
        .await?;
        let observation = resource_observation("rollback", "v1")?;
        let result = store
            .commit_page(pages::terminal_page(lease, vec![observation], 2))
            .await;
        assert!(matches!(result, Err(StoreError::Postgres(sqlx::Error::Database(ref db))) if db.constraint() == Some("reject_outbox_accounting")), "outbox constraint did not reject the write");
        let counts: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.projection_outbox)",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(counts, (0, 0));
        assert_eq!(store.projection_state().await?.pending, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn current_and_stale_acknowledgments_keep_the_exact_count() -> TestResult {
    with_store(2, async |store, pool| {
        commit_resource(store, "ack-first", "ack-resource", "v1").await?;
        assert_accounting(store, pool).await?;
        let old = store
            .drain_projection(1)
            .await?
            .first()
            .ok_or("missing first projection")?
            .revision;

        commit_resource(store, "ack-second", "ack-resource", "v2").await?;
        assert_accounting(store, pool).await?;
        let key = pages::key("ack-resource")?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::new(key.clone(), old)?)
                .await?,
            0
        );
        assert_accounting(store, pool).await?;

        let current = store
            .drain_projection(1)
            .await?
            .first()
            .ok_or("missing current projection")?
            .revision;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::new(key.clone(), current)?)
                .await?,
            1
        );
        assert_accounting(store, pool).await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::new(key, current)?)
                .await?,
            0
        );
        assert_accounting(store, pool).await?;

        store.request_graph_rebuild().await?;
        assert_accounting(store, pool).await?;
        let old_rebuild = store
            .drain_projection(1)
            .await?
            .first()
            .ok_or("missing first rebuild marker")?
            .revision;
        store.request_graph_rebuild().await?;
        assert_accounting(store, pool).await?;
        let current_rebuild = store
            .drain_projection(1)
            .await?
            .first()
            .ok_or("missing current rebuild marker")?
            .revision;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(old_rebuild)?)
                .await?,
            0
        );
        assert_accounting(store, pool).await?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::full_rebuild(current_rebuild)?)
                .await?,
            1
        );
        assert_accounting(store, pool).await?;
        Ok(())
    })
    .await
}

async fn commit_resource(store: &PgStore, sweep: &str, id: &str, version: &str) -> TestResult {
    let lease = pages::seed(store, sweep).await?;
    let observation = resource_observation(id, version)?;
    store
        .commit_page(pages::terminal_page(lease, vec![observation], 2))
        .await?;
    Ok(())
}

fn resource_observation(
    id: &str,
    version: &str,
) -> TestResult<inventory_core::inventory::Observation> {
    Ok(pages::observation(
        id,
        [(
            5,
            inventory_core::record::Value::Bytes(version.as_bytes().to_vec()),
        )],
        inventory_core::record::Exclusions::none(),
    )?)
}

async fn fill_with_dummies(pool: &PgPool, count: i64) -> TestResult {
    let inserted = sqlx::query(
        "INSERT INTO inventory.projection_outbox(resource_key,revision,deleted,full_rebuild) SELECT convert_to('test-capacity-'||item::text,'UTF8'),nextval('inventory.projection_revision_seq'),false,false FROM generate_series(1::bigint,$1::bigint) AS item",
    )
    .bind(count)
    .execute(pool)
    .await?
    .rows_affected();
    assert_eq!(inserted, u64::try_from(count)?);
    sqlx::query("UPDATE inventory.metadata SET value=convert_to((SELECT count(*)::text FROM inventory.projection_outbox),'UTF8') WHERE key='projection_outbox_pending_count'")
        .execute(pool)
        .await?;
    Ok(())
}

async fn assert_accounting(store: &PgStore, pool: &PgPool) -> TestResult {
    let physical: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.projection_outbox")
        .fetch_one(pool)
        .await?;
    let stored: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT value FROM inventory.metadata WHERE key='projection_outbox_pending_count'",
    )
    .fetch_optional(pool)
    .await?;
    assert_eq!(stored, Some(physical.to_string().into_bytes()));
    assert_eq!(
        store.projection_state().await?.pending,
        u64::try_from(physical)?
    );
    Ok(())
}
