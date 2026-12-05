use super::projection::{apply_resource_row, row_from_row};
use super::*;
use cmdb_view::{DatabaseSnapshot, ViewError};
use inventory_read::model::{PageCursor, ResourceRow, resource_key};

pub(super) async fn enrich_graph(
    snapshot: &mut DatabaseSnapshot,
    graph: &mut Graph,
) -> Result<(), String> {
    let keys = graph
        .nodes
        .iter()
        .map(|row| resource_key([&row.account, &row.region, &row.kind, &row.id]))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let rows = snapshot
        .rows_for_keys(&keys)
        .await
        .map_err(|error| error.to_string())?;
    let mut rows = rows.into_iter().peekable();
    graph
        .nodes
        .iter_mut()
        .zip(keys)
        .try_for_each(|(node, key)| {
            if let Some(stored) = rows.next_if(|stored| stored.key == key) {
                apply_resource_row(node, stored)?;
            }
            Ok::<_, String>(())
        })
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

/// Finishes the database transaction before publishing results to the UI.
async fn read_snapshot<T>(
    database: &Database,
    query: impl AsyncFnOnce(&mut DatabaseSnapshot) -> Result<T, ViewError>,
) -> Result<T, String> {
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let result = query(&mut snapshot).await;
    let finished = snapshot.finish().await;
    let page = result.map_err(|error| error.to_string())?;
    finished.map_err(|error| error.to_string())?;
    Ok(page)
}

fn project_rows(rows: &[ResourceRow]) -> Result<Vec<Row>, String> {
    rows.iter().map(row_from_row).collect()
}

pub(super) async fn refresh_page(
    database: &Database,
    filter: Filter,
) -> (WorkerEvent, Option<PageCursor>) {
    let resource_filter = resource_filter(filter);
    let result = tokio::time::timeout(Duration::from_secs(10), async {
        let (page, counts) = read_snapshot(database, async |snapshot| {
            let page = snapshot
                .page_rows(
                    &resource_filter,
                    PageRequest {
                        limit: PAGE_LIMIT,
                        after: None,
                    },
                )
                .await?;
            Ok((page, snapshot.counts().await?))
        })
        .await?;
        let rows = project_rows(&page.rows)?;
        Ok((counts, rows, page.total_matching, page.next))
    })
    .await;
    match result {
        Ok(Ok((counts, rows, total, next))) => {
            let event = WorkerEvent::Snapshot {
                counts: Counts {
                    accounts: counts.accounts,
                    regions: counts.regions,
                    services: counts.services,
                    resources: counts.resources,
                },
                rows,
                total,
                has_more: next.is_some(),
                error: None,
            };
            (event, next)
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
                has_more: false,
                error: Some("inventory page changed; no further rows for this filter".to_owned()),
            };
        }
    };
    let resource_filter = resource_filter(filter.clone());
    let result = tokio::time::timeout(Duration::from_secs(10), async {
        let page = read_snapshot(&state.database, async |snapshot| {
            snapshot
                .page_row_slice(
                    &resource_filter,
                    PageRequest {
                        limit: PAGE_LIMIT,
                        after: Some(after),
                    },
                )
                .await
        })
        .await?;
        let rows = project_rows(&page.rows)?;
        Ok((rows, page.next))
    })
    .await;
    match result {
        Ok(Ok((rows, next))) => {
            state.page.next = next;
            WorkerEvent::PageMore {
                filter,
                rows,
                has_more: state.page.next.is_some(),
                error: None,
            }
        }
        Ok(Err(error)) => failed_page(filter, state.page.next.is_some(), error),
        Err(_) => failed_page(
            filter,
            state.page.next.is_some(),
            "inventory query timed out after 10 seconds".to_owned(),
        ),
    }
}

fn failed_page(filter: Filter, has_more: bool, error: String) -> WorkerEvent {
    // The caller keeps its cursor after a failed read, allowing a retry.
    WorkerEvent::PageMore {
        filter,
        rows: Vec::new(),
        has_more,
        error: Some(error),
    }
}

pub(super) async fn query_graph(state: &mut WorkerState, node: Option<GraphNode>) -> WorkerEvent {
    let event = match node {
        Some(node) => {
            state
                .graph
                .expand_with_database(&state.database, node)
                .await
        }
        None => state.graph.refresh_with_database(&state.database).await,
    };
    let WorkerEvent::Graph {
        mut graph,
        error: None,
    } = event
    else {
        return event;
    };
    if graph.postgres_fallback {
        return WorkerEvent::Graph { graph, error: None };
    }
    let mut snapshot = match state.database.snapshot().await {
        Ok(s) => s,
        Err(error) => {
            return WorkerEvent::Graph {
                graph,
                error: Some(format!("Failed to open snapshot for enrichment · {error}")),
            };
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(2), async {
        enrich_graph(&mut snapshot, &mut graph).await?;
        snapshot.finish().await.map_err(|error| error.to_string())
    })
    .await;
    let error = match result {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(format!("Database snapshot detail query failed · {error}")),
        Err(_) => Some("Database snapshot detail query timed out after 2 seconds".to_owned()),
    };
    WorkerEvent::Graph { graph, error }
}
