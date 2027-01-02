mod render;
mod scope;

use self::render::{ScopeRead, render};
use self::scope::{FRONTIER_EDGES, FrontierAction, NODE_EDGES, ScopeAccumulator, resource_filter};
use crate::cli::MapArgs;
use anyhow::{Context, Result};
use inventory_read::model::{EdgeDirection, ResourceFilter};
use std::{io::Write, time::Duration};
use tokio_util::sync::CancellationToken;

pub(super) async fn run(options: MapArgs) -> Result<String> {
    crate::signal_watcher::interruptible(&CancellationToken::new(), Box::pin(draw(options))).await
}

async fn draw(options: MapArgs) -> Result<String> {
    let url = std::env::var(&options.database_env)
        .with_context(|| format!("set {} to a PostgreSQL reader URL", options.database_env))?;
    let filter = resource_filter(&options);
    let timeout = Duration::from_millis(options.statement_timeout_ms);
    let database = inventory_read::pg::Database::open_topology(&url, timeout).await?;
    let read = match database.snapshot().await {
        Ok(mut snapshot) => {
            let read = read_scope(&mut snapshot, &filter, usize::from(options.max_resources)).await;
            let finish = snapshot.finish().await;
            database.close().await;
            crate::command_output::settle(read, finish.map_err(Into::into))?
        }
        Err(error) => {
            database.close().await;
            return Err(error.into());
        }
    };
    let (text, summary) = render(&read, options.format)?;
    writeln!(
        std::io::stderr().lock(),
        "aws-inventory: map has {} resources and {} relationships; {} relationships to resources outside this scope were left out",
        summary.resources,
        summary.relationships,
        summary.outside_scope
    )?;
    Ok(text)
}

async fn read_scope(
    snapshot: &mut inventory_read::pg::Snapshot,
    filter: &ResourceFilter,
    max_resources: usize,
) -> Result<ScopeRead> {
    let mut accumulator = ScopeAccumulator::new(max_resources);
    let mut next_request = Some(ScopeAccumulator::initial_page_request());
    while let Some(request) = next_request {
        let page = snapshot.page_row_slice(filter, request).await?;
        next_request =
            accumulator.record_page(page.rows.into_iter().map(|row| row.key), page.next)?;
    }
    for batch in accumulator.frontier_batches() {
        let frontier = snapshot
            .edge_frontier(&batch, FRONTIER_EDGES, EdgeDirection::Outgoing)
            .await?;
        for (node, (node_edges, more)) in batch.iter().zip(frontier) {
            record_frontier(snapshot, &mut accumulator, node, node_edges, more).await?;
        }
    }
    Ok(accumulator.finish())
}

async fn record_frontier(
    snapshot: &mut inventory_read::pg::Snapshot,
    accumulator: &mut ScopeAccumulator,
    node: &inventory_read::model::GraphNode,
    node_edges: Vec<inventory_read::model::GraphEdge>,
    more: bool,
) -> Result<()> {
    match accumulator.record_frontier_entry(node_edges, more)? {
        FrontierAction::Accepted => Ok(()),
        FrontierAction::ReadBounded => {
            let (all, still_more) = snapshot.outgoing_edges_bounded(node, NODE_EDGES).await?;
            accumulator.record_bounded_edges(node, all, still_more)
        }
    }
}
