mod postgres_support;

use futures_util::FutureExt;
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionAck, ProjectionDelivery, ProjectionError,
    ProjectionSnapshotRead, ProjectionStore, StoreError, run_projection,
};
use inventory_graph::falkor::FalkorDb;
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};

const CAPACITY_ERROR: &str = "PostgreSQL projection requires at least two pool connections";

async fn with_store(connections: u32, check: impl AsyncFn(&PgStore) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::new(connections)?).await?;
    let result = check(&store).await;
    store.close().await;
    database.finish().await?;
    result
}

#[tokio::test]
async fn single_connection_store_rejects_projection_run_without_losing_pending_work() -> TestResult
{
    with_store(1, async |store| {
        // One connection remains valid for ordinary storage operations.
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
    with_store(1, async |store| {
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
    with_store(2, async |store| {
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
