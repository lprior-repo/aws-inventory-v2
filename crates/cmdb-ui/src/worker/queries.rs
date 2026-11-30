use super::projection::row_from_row;
use super::*;

async fn enrich_graph(
    mut snapshot: cmdb_view::DatabaseSnapshot,
    graph: &mut Graph,
) -> Result<(), String> {
    for row in graph.nodes.iter_mut().take(DEFAULT_GRAPH_LIMITS.nodes) {
        let node = inventory_read::model::GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        };
        if let Some(resource) = snapshot
            .detail(&node)
            .await
            .map_err(|error| error.to_string())?
        {
            *row = row_from_resource(&resource)?;
        }
    }
    snapshot.finish().await.map_err(|error| error.to_string())
}

fn resource_filter(filter: Filter) -> ResourceFilter {
    ResourceFilter {
        account: filter.account,
        region: filter.region,
        kind: filter.kind,
        text: (!filter.query.is_empty()).then_some(filter.query),
        tag: filter.tag,
    }
}

/// Reads one keyset page; the returned cursor continues the same filter.
async fn read_page(
    database: &Database,
    resource_filter: &ResourceFilter,
    after: Option<inventory_read::model::PageCursor>,
    with_counts: bool,
) -> Result<
    (
        Option<inventory_read::model::DatabaseCounts>,
        ResourcePageRows,
    ),
    String,
> {
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let result = async {
        let page = snapshot
            .page_rows(
                resource_filter,
                PageRequest {
                    limit: PAGE_LIMIT,
                    after,
                },
            )
            .await
            .map_err(|error| error.to_string())?;
        let counts = if with_counts {
            Some(snapshot.counts().await.map_err(|error| error.to_string())?)
        } else {
            None
        };
        let rows = page
            .rows
            .iter()
            .map(row_from_row)
            .collect::<Result<Vec<_>, _>>()?;
        Ok::<_, String>((
            counts,
            ResourcePageRows {
                rows,
                next: page.next,
                total: page.total_matching,
            },
        ))
    }
    .await;
    // Publishing can block the worker thread; dropping the snapshot only queues a rollback.
    let finished = snapshot.finish().await;
    let page = result?;
    finished.map_err(|error| error.to_string())?;
    Ok(page)
}

struct ResourcePageRows {
    rows: Vec<Row>,
    next: Option<inventory_read::model::PageCursor>,
    total: u64,
}

pub(super) async fn refresh_page(
    database: &Database,
    filter: Filter,
) -> (WorkerEvent, Option<inventory_read::model::PageCursor>) {
    let resource_filter = resource_filter(filter);
    let result = tokio::time::timeout(
        Duration::from_secs(10),
        read_page(database, &resource_filter, None, true),
    )
    .await;
    match result {
        Ok(Ok((counts, page))) => {
            let event = WorkerEvent::Snapshot {
                counts: counts.map(Counts::from).unwrap_or_default(),
                rows: page.rows,
                total: page.total,
                error: None,
            };
            (event, page.next)
        }
        Ok(Err(error)) => (database_error(error), None),
        Err(_) => (
            database_error("inventory query timed out after 10 seconds".to_owned()),
            None,
        ),
    }
}

/// Loads the page after the cursor left by the last refresh for `filter`.
/// Stale requests (other filter or exhausted cursor) are answered with an error
/// and never advance the cursor.
pub(super) async fn load_more(state: &mut WorkerState, filter: Filter) -> WorkerEvent {
    let after = match (&state.page.next, state.page.filter == filter) {
        (Some(after), true) => after.clone(),
        _ => {
            return WorkerEvent::PageMore {
                filter,
                rows: Vec::new(),
                total: 0,
                error: Some("inventory page changed; no further rows for this filter".to_owned()),
            };
        }
    };
    let resource_filter = resource_filter(filter.clone());
    let result = tokio::time::timeout(
        Duration::from_secs(10),
        read_page(&state.database, &resource_filter, Some(after), false),
    )
    .await;
    match result {
        Ok(Ok((_, page))) => {
            state.page.next = page.next;
            WorkerEvent::PageMore {
                filter,
                rows: page.rows,
                total: page.total,
                error: None,
            }
        }
        Ok(Err(error)) => WorkerEvent::PageMore {
            filter,
            rows: Vec::new(),
            total: 0,
            error: Some(error),
        },
        Err(_) => WorkerEvent::PageMore {
            filter,
            rows: Vec::new(),
            total: 0,
            error: Some("inventory query timed out after 10 seconds".to_owned()),
        },
    }
}

pub(super) async fn query_graph(state: &mut WorkerState, node: Option<GraphNode>) -> WorkerEvent {
    let event = match node {
        Some(node) => state.graph.expand(node).await,
        None => state.graph.refresh().await,
    };
    let WorkerEvent::Graph {
        mut graph,
        error: None,
    } = event
    else {
        return event;
    };
    let snapshot = match state.database.snapshot().await {
        Ok(s) => s,
        Err(error) => {
            return WorkerEvent::Graph {
                graph,
                error: Some(format!("Failed to open snapshot for enrichment · {error}")),
            };
        }
    };
    let result =
        tokio::time::timeout(Duration::from_secs(2), enrich_graph(snapshot, &mut graph)).await;
    let error = match result {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(format!("Database snapshot detail query failed · {error}")),
        Err(_) => Some("Database snapshot detail query timed out after 2 seconds".to_owned()),
    };
    WorkerEvent::Graph { graph, error }
}

impl From<inventory_read::model::DatabaseCounts> for Counts {
    fn from(value: inventory_read::model::DatabaseCounts) -> Self {
        Self {
            accounts: value.accounts,
            regions: value.regions,
            services: value.services,
            resources: value.resources,
        }
    }
}
