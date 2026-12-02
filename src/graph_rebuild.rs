use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_config_from_env};
use anyhow::{Context, Result, ensure};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, ProjectionReport, ProjectionStore, run_projection,
};
use serde_json::{Value, json};
use std::path::Path;

const PROJECTION_BATCH: u16 = 1000;

pub async fn run(
    database: &str,
    catalog: &Path,
    graph_url: &str,
    graph_name: &str,
) -> Result<Value> {
    let url = DatabaseUrl::parse(database)?;
    let bytes = read_catalog(catalog)?;
    let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
    let store = PgStore::open(&url, write_config_from_env()?, &runtime).await?;
    let store = open_current(store, &runtime).await?;
    let result = rebuild(&store, graph_url, graph_name).await;
    store.close().await;
    result
}

async fn rebuild(store: &PgStore, graph_url: &str, graph_name: &str) -> Result<Value> {
    store.request_graph_rebuild().await?;
    let last = drain_projection(store, graph_url, graph_name, None).await?;
    ensure!(
        !last.offline,
        "FalkorDB is offline; graph {graph_name} was not rebuilt"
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

pub(crate) async fn drain_projection<S: ProjectionStore>(
    store: &S,
    endpoint: &str,
    graph: &str,
    max_batches: Option<u32>,
) -> Result<ProjectionReport> {
    let backend = inventory_graph::falkor::FalkorDb::connect(endpoint, graph)?;
    let mut remaining = max_batches;
    loop {
        if let (Some(left), Some(max)) = (&mut remaining, max_batches) {
            *left = left
                .checked_sub(1)
                .with_context(|| format!("projection exceeds its {max}-batch budget"))?;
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
