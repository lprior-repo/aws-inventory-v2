use crate::catalog::read_catalog;
use anyhow::{Context, Result, ensure};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{BinaryStore, InventoryStore, ProjectionReport, run_projection};
use serde_json::{Value, json};
use std::path::PathBuf;

const PROJECTION_BATCH: u16 = 1000;

pub async fn run(
    database: PathBuf,
    catalog: PathBuf,
    graph_url: String,
    graph_name: String,
) -> Result<Value> {
    ensure!(
        database.is_file(),
        "database does not exist: {}",
        database.display()
    );
    let bytes = read_catalog(&catalog)?;
    RuntimeCatalog::from_bytes(&bytes).context("validating runtime catalog")?;
    let store = BinaryStore::open_with_catalog(&database, &bytes).await?;
    store.request_graph_rebuild().await?;
    let last = drain_projection(&store, &graph_url, &graph_name, None).await?;
    ensure!(
        !last.offline,
        "FalkorDB at {graph_url} is offline; graph {graph_name} was not rebuilt"
    );
    let state = store.projection_state().await?;
    ensure!(
        state.pending == 0 && !state.rebuild_required,
        "graph {graph_name} rebuild incomplete: pending={} rebuild_required={}",
        state.pending,
        state.rebuild_required
    );
    Ok(json!({
        "status": "rebuilt",
        "graph": graph_name,
        "pending": state.pending,
    }))
}

pub(crate) async fn drain_projection<S: InventoryStore>(
    store: &S,
    endpoint: &str,
    graph: &str,
    max_batches: Option<u32>,
) -> Result<ProjectionReport> {
    let backend = inventory_graph::falkor::FalkorDb::connect(endpoint, graph)?;
    let mut remaining = max_batches;
    loop {
        if let (Some(left), Some(max)) = (&mut remaining, max_batches) {
            ensure!(*left != 0, "projection exceeds its {max}-batch budget");
            *left -= 1;
        }
        let report = run_projection(store, &backend, PROJECTION_BATCH).await?;
        if report.offline
            || report.rebuild_incomplete
            || report.pending == 0
            || report.acknowledged == 0
        {
            return Ok(report);
        }
    }
}
