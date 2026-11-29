#[path = "postgres_support/pages.rs"]
mod pages;
mod postgres_support;

use inventory_core::record::Exclusions;
use inventory_engine::inventory::{
    FleetOwner, InventoryStore, PgStore, PgWriteConfig, ProjectionSnapshotRead, StoreError,
};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;
use std::time::Duration;

async fn run(check: impl AsyncFn(&PgStore, &PgPool) -> TestResult) -> TestResult {
    pages::run(async |_, pool, url| {
        let store = PgStore::open(url, PgWriteConfig::new(1)?).await?;
        let result = tokio::time::timeout(Duration::from_secs(10), check(&store, pool)).await;
        tokio::time::timeout(Duration::from_secs(10), store.close()).await?;
        result?
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_invalid_projection_limits_when_reads_fail_then_connection_is_reusable() -> TestResult
{
    run(async |store, _| {
        let key = pages::key("missing")?;
        for limit in [0, 1001] {
            assert!(matches!(
                store.projection_resources(None, limit).await,
                Err(StoreError::Invalid("projection page size exceeds bounds"))
            ));
            assert!(matches!(
                store.projection_edges(None, limit).await,
                Err(StoreError::Invalid("projection page size exceeds bounds"))
            ));
            assert!(matches!(
                store.projection_edges_for(&key, None, limit).await,
                Err(StoreError::Invalid("projection page size exceeds bounds"))
            ));
        }
        store.request_graph_rebuild().await?;
        assert!(store.projection_state().await?.rebuild_required);
        assert!(store.projection_resources(None, 1).await?.is_empty());
        assert_eq!(store.projection_resource(&key).await?, None);
        assert!(store.projection_edges(None, 1).await?.edges.is_empty());
        assert!(
            store
                .projection_edges_for(&key, None, 1)
                .await?
                .edges
                .is_empty()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_projection_rows_when_store_and_fleet_read_then_snapshot_pages_match() -> TestResult {
    run(async |store, pool| {
        let owner = FleetOwner::parse("00000000-0000-0000-0000-000000000001")?;
        let lease = store
            .claim_fleet(&pages::key("a")?.account, &owner, &[0; 32], 30_000)
            .await?
            .ok_or("missing fleet lease")?;
        seed(store, pool).await?;
        check_pages(store).await?;
        check_pages(&store.fleet_store(&lease)).await?;
        store.release_fleet(&lease).await?;
        Ok(())
    })
    .await
}

async fn seed(store: &PgStore, pool: &PgPool) -> TestResult {
    let lease = pages::seed(store, "projection").await?;
    let observations = ["a", "b", "c"]
        .into_iter()
        .map(|id| pages::observation(id, [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    store
        .commit_page(pages::page(lease, observations, 1, 2))
        .await?;
    sqlx::query("INSERT INTO inventory.edges SELECT source.account,source.region,source.kind,source.id,target.account,target.region,target.kind,target.id,'contains','model' FROM inventory.resources source CROSS JOIN inventory.resources target WHERE source.id='a' AND target.id IN ('b','c')")
        .execute(pool)
        .await?;
    Ok(())
}

async fn check_pages(store: &impl InventoryStore) -> TestResult {
    let key = pages::key("a")?;
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resources = snapshot.resources(None, 10).await?;
    let resource = snapshot.resource(&key).await?;
    let edges = snapshot.edges(None, 1).await?;
    let incident = snapshot.edges_for(&key, None, 1).await?;
    let next_resources = snapshot.resources(Some(key.clone()), 1).await?;
    let edge_cursor = edges.next.clone().ok_or("missing edge continuation")?;
    let incident_cursor = incident
        .next
        .clone()
        .ok_or("missing incident continuation")?;
    let next_edges = snapshot.edges(Some(edge_cursor.clone()), 1).await?;
    let next_incident = snapshot
        .edges_for(&key, Some(incident_cursor.clone()), 1)
        .await?;
    snapshot.finish().await?;
    assert_eq!(resources.len(), 3);
    assert_eq!(resource.as_ref().map(|row| &row.key), Some(&key));
    assert_eq!(edges.edges.len(), 1);
    assert_eq!(next_edges.edges.len(), 1);
    assert!(next_edges.next.is_none());
    assert_eq!(store.projection_resources(None, 10).await?, resources);
    assert_eq!(store.projection_resource(&key).await?, resource);
    assert_eq!(store.projection_edges(None, 1).await?, edges);
    assert_eq!(store.projection_edges_for(&key, None, 1).await?, incident);
    assert_eq!(
        store.projection_resources(Some(key.clone()), 1).await?,
        next_resources
    );
    assert_eq!(
        store.projection_edges(Some(edge_cursor), 1).await?,
        next_edges
    );
    assert_eq!(
        store
            .projection_edges_for(&key, Some(incident_cursor), 1)
            .await?,
        next_incident
    );
    Ok(())
}
