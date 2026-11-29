mod postgres_support;
use inventory_core::{inventory::Observation, record::Value};
use inventory_engine::inventory::{PgStore, ProjectionAck, ProjectionStore};
use postgres_support::{TestResult, registry};
#[path = "postgres_support/pages.rs"]
#[allow(
    dead_code,
    reason = "shared via #[path]; this target only needs terminal pages"
)]
mod pages;
use pages::{key, observation, seed, terminal_page};

async fn commit_sweep(
    store: &PgStore,
    sweep: &str,
    observations: Vec<Observation>,
    at: i64,
) -> TestResult {
    let lease = seed(store, sweep).await?;
    store
        .commit_page(terminal_page(lease, observations, at))
        .await?;
    Ok(())
}

async fn acknowledge_initial(store: &PgStore, expected: usize) -> TestResult {
    let delivered = store.drain_projection(100).await?;
    assert_eq!(delivered.len(), expected, "initial upserts");
    for entry in delivered {
        assert!(!entry.deleted, "initial observation must not be a deletion");
        let key = entry.key.ok_or("initial observation has no resource key")?;
        let ack = ProjectionAck::new(key, entry.revision)?;
        assert_eq!(store.ack_projection(ack).await?, 1);
    }
    Ok(())
}

#[tokio::test]
async fn given_one_changed_resource_when_reprojecting_then_only_that_key_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        commit_sweep(
            store,
            "initial",
            vec![
                observation("thing-1", [(2, Value::Int(7))], Default::default())?,
                observation("thing-2", [], Default::default())?,
            ],
            101,
        )
        .await?;
        acknowledge_initial(store, 2).await?;

        commit_sweep(
            store,
            "re-sweep",
            vec![
                observation("thing-1", [(2, Value::Int(8))], Default::default())?,
                observation("thing-2", [], Default::default())?,
            ],
            201,
        )
        .await?;

        let pending = store.drain_projection(100).await?;
        let changed_key = key("thing-1")?;
        assert!(
            matches!(pending.as_slice(), [entry] if entry.key.as_ref() == Some(&changed_key)
                && !entry.deleted && !entry.full_rebuild),
            "expected only an upsert for {changed_key:?}, got {pending:?}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn given_deleted_resource_when_projecting_then_deletion_entry_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        commit_sweep(
            store,
            "initial",
            vec![observation("thing-1", [], Default::default())?],
            101,
        )
        .await?;
        acknowledge_initial(store, 1).await?;

        commit_sweep(store, "first-miss", Vec::new(), 201).await?;
        let pending = store.drain_projection(100).await?;
        assert!(
            pending.is_empty(),
            "first miss must not enqueue a deletion: {pending:?}"
        );

        commit_sweep(store, "second-miss", Vec::new(), 301).await?;

        let pending = store.drain_projection(100).await?;
        let deleted_key = key("thing-1")?;
        assert!(
            matches!(pending.as_slice(), [entry] if entry.key.as_ref() == Some(&deleted_key)
                && entry.deleted && !entry.full_rebuild),
            "expected only a deletion for {deleted_key:?}, got {pending:?}"
        );
        Ok(())
    })
    .await
}
