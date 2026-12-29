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

#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
mod postgres_support;

use inventory_engine::inventory::{PgWriteConfig, ProjectionStore, run_projection};
use std::env;

static LIVE_DATABASE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
#[ignore = "requires AWS_INVENTORY_PROJECTION_DATABASE and an explicit connected FalkorDB"]
async fn live_falkor_delivery_acknowledges_only_sent_revisions()
-> Result<(), Box<dyn std::error::Error>> {
    let _database_owner = LIVE_DATABASE.lock().await;
    let database = env::var("AWS_INVENTORY_PROJECTION_DATABASE")?;
    let endpoint = env::var("AWS_INVENTORY_PROJECTION_URL")?;
    let graph = env::var("AWS_INVENTORY_PROJECTION_GRAPH")?;
    let store = crate::inventory_projection_live::catalog_store::open_store(
        &database,
        PgWriteConfig::default(),
    )
    .await?;
    let result = connected(&store, &endpoint, &graph).await;
    store.close().await;
    result
}

async fn connected<S: ProjectionStore>(
    store: &S,
    endpoint: &str,
    graph: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let before = store.projection_state().await?;
    if before.pending == 0 {
        return Err("live projection test requires pending outbox work".into());
    }
    let backend = inventory_graph::falkor::FalkorDb::connect(endpoint, graph)?;
    let result = run_projection(store, &backend, 32).await?;
    if result.offline || result.acknowledged == 0 || result.pending >= before.pending {
        return Err("live Falkor delivery did not acknowledge the sent outbox revisions".into());
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires AWS_INVENTORY_PROJECTION_DATABASE and pending projection work"]
async fn offline_falkor_keeps_every_pending_revision() -> Result<(), Box<dyn std::error::Error>> {
    let _database_owner = LIVE_DATABASE.lock().await;
    let database = env::var("AWS_INVENTORY_PROJECTION_DATABASE")?;
    let store = crate::inventory_projection_live::catalog_store::open_store(
        &database,
        PgWriteConfig::default(),
    )
    .await?;
    let result = offline(&store).await;
    store.close().await;
    result
}

async fn offline<S: ProjectionStore>(store: &S) -> Result<(), Box<dyn std::error::Error>> {
    let before = store.projection_state().await?;
    let revisions = store.drain_projection(32).await?;
    if before.pending == 0 || revisions.is_empty() {
        return Err("offline projection test requires pending outbox work".into());
    }
    let backend =
        inventory_graph::falkor::FalkorDb::connect("redis://127.0.0.1:1", "offline_contract")?;
    let result = run_projection(store, &backend, 32).await?;
    let after = store.drain_projection(32).await?;
    if !result.offline
        || result.acknowledged != 0
        || result.pending != before.pending
        || after != revisions
    {
        return Err("offline projection changed durable outbox revisions".into());
    }
    Ok(())
}
