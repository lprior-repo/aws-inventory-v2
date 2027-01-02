use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_config_from_env};
use crate::signal_watcher::INTERRUPTED;
use anyhow::{Context, Result, ensure};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, ProjectionReport, ProjectionStore, run_projection,
};
use serde_json::{Value, json};
use std::path::Path;
use tokio_util::sync::CancellationToken;

const PROJECTION_BATCH: u16 = 1000;

pub async fn run(
    database: &str,
    catalog: &Path,
    graph_url: &str,
    graph_name: &str,
) -> Result<Value> {
    let cancel = CancellationToken::new();
    let work = rebuild_stored(database, catalog, graph_url, graph_name, &cancel);
    crate::signal_watcher::supervise(&cancel, Box::pin(work)).await
}

async fn rebuild_stored(
    database: &str,
    catalog: &Path,
    graph_url: &str,
    graph_name: &str,
    cancel: &CancellationToken,
) -> Result<Value> {
    let url = DatabaseUrl::parse(database)?;
    let bytes = read_catalog(catalog)?;
    let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
    let config = write_config_from_env()?;
    let store = cancel
        .run_until_cancelled(async {
            let store = PgStore::open(&url, config, &runtime).await?;
            open_current(store, &runtime).await
        })
        .await
        .context(INTERRUPTED)??;
    let result = rebuild(&store, graph_url, graph_name, cancel).await;
    store.close().await;
    result
}

async fn rebuild(
    store: &PgStore,
    graph_url: &str,
    graph_name: &str,
    cancel: &CancellationToken,
) -> Result<Value> {
    store.request_graph_rebuild().await?;
    let last = drain_projection(store, graph_url, graph_name, None, cancel).await?;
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
    cancel: &CancellationToken,
) -> Result<ProjectionReport> {
    let backend = inventory_graph::falkor::FalkorDb::connect(endpoint, graph)?;
    drain_batches(max_batches, cancel, async || {
        Ok(run_projection(store, &backend, PROJECTION_BATCH).await?)
    })
    .await
}

async fn drain_batches(
    max_batches: Option<u32>,
    cancel: &CancellationToken,
    mut deliver: impl AsyncFnMut() -> Result<ProjectionReport>,
) -> Result<ProjectionReport> {
    let mut remaining = max_batches;
    loop {
        if let (Some(left), Some(max)) = (&mut remaining, max_batches) {
            *left = left
                .checked_sub(1)
                .with_context(|| format!("projection exceeds its {max}-batch budget"))?;
        }
        let report = cancel
            .run_until_cancelled(deliver())
            .await
            .context(INTERRUPTED)??;
        if report.offline
            || report.rebuild_incomplete
            || report.pending == 0
            || report.acknowledged == 0
        {
            return Ok(report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn backlog() -> ProjectionReport {
        ProjectionReport {
            acknowledged: 1,
            pending: 1,
            offline: false,
            rebuild_incomplete: false,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_queue_that_never_empties_stops_when_cancelled() -> Result<()> {
        let cancel = CancellationToken::new();
        let mut batches = 0_u32;
        let drained = drain_batches(None, &cancel, async || {
            batches = batches.saturating_add(1);
            if batches == 3 {
                cancel.cancel();
            }
            Ok(backlog())
        })
        .await;
        assert_eq!(
            drained.err().map(|error| error.to_string()),
            Some(INTERRUPTED.to_owned())
        );
        assert_eq!(batches, 3);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn a_stalled_batch_stops_when_cancelled() -> Result<()> {
        let cancel = CancellationToken::new();
        let drained = tokio::time::timeout(Duration::from_secs(1), async {
            tokio::join!(
                drain_batches(None, &cancel, async || std::future::pending().await),
                async { cancel.cancel() },
            )
            .0
        })
        .await?;
        assert_eq!(
            drained.err().map(|error| error.to_string()),
            Some(INTERRUPTED.to_owned())
        );
        Ok(())
    }
}
