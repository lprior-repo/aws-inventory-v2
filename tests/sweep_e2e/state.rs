#[path = "state/graph.rs"]
mod graph;
#[path = "state/oracle.rs"]
mod oracle;
#[path = "state/postgres.rs"]
mod postgres;

use anyhow::{Context, Result, ensure};
use inventory_engine::inventory::ProjectionEdgeHeader;
use inventory_harness::inventory_seed::TypedSeedOracle;
pub(super) use inventory_harness::postgres::TestDatabase as Database;

pub(super) async fn create_database() -> Result<Database> {
    Ok(Database::create(&inventory_harness::postgres::admin_url()?).await?)
}

pub(super) use graph::assert_graph;
type MissCounters = Vec<(String, String, String, String, Vec<u8>, i64)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct InventorySnapshot {
    pub(super) resources: Vec<(inventory_core::inventory::ResourceKey, [u8; 32])>,
    pub(super) edges: Vec<ProjectionEdgeHeader>,
    pub(super) miss_counters: MissCounters,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActiveCheckpoint {
    pub(super) sweep_id: String,
    pub(super) resources_observed: u64,
    pub(super) work_pending: u64,
}

pub(super) async fn database_snapshot(
    database: &Database,
    oracle: &TypedSeedOracle,
) -> Result<InventorySnapshot> {
    let snapshot = checkpoint_snapshot(database).await?;
    oracle::assert_seeded_rows(oracle, &snapshot)?;
    Ok(snapshot)
}

pub(super) async fn checkpoint_snapshot(database: &Database) -> Result<InventorySnapshot> {
    postgres::snapshot(database.url()).await
}

pub(super) async fn active_checkpoint(database: &Database) -> Result<ActiveCheckpoint> {
    postgres::active(database.url()).await
}

pub(super) async fn assert_sweep_finished(database: &Database, sweep: &str) -> Result<()> {
    postgres::finished(database.url(), sweep).await
}
