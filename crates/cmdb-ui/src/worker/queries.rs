use super::estate::{Deployed, DeploymentRule};
use super::projection::apply_resource_row;
use super::*;
use cmdb_view::DatabaseSnapshot;
use inventory_read::model::resource_key;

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

/// Reclassifies the inventory when its stored content changed since the last
/// pass, re-reads every deployed row and answers with the first page of those
/// matching `filter`. The second event is the estate map, sent only when the
/// deployed set was reclassified.
pub(super) async fn refresh_page(
    state: &mut WorkerState,
    filter: Filter,
) -> (WorkerEvent, Option<WorkerEvent>) {
    let (event, estate, next) = match refresh_deployed(state).await {
        Ok(estate) => {
            let (rows, total, next) = page_of(&state.deployed, &filter, 0);
            let event = WorkerEvent::Snapshot {
                counts: state.deployed.counts(),
                rows,
                total,
                has_more: next.is_some(),
                error: None,
            };
            (event, estate, next)
        }
        Err(error) => (database_error(error), None, None),
    };
    state.page = PageState::new(filter, next);
    (event, estate)
}

/// Runs one classification-and-reload pass in a single snapshot, finishing the
/// database transaction before anything is published to the UI.
///
/// The snapshot and its revision are read within the refresh timeout; the pass
/// then gets the classify timeout when the stored content changed. A new
/// classification replaces the last one only after its rows and estate map
/// were read and the snapshot finished, so an abandoned pass leaves the last
/// one stale and the next refresh classifies and sends the estate again.
async fn refresh_deployed(state: &mut WorkerState) -> Result<Option<WorkerEvent>, String> {
    let timeouts = state.timeouts;
    let timed_out = |limit: Duration| {
        format!(
            "inventory query timed out after {} seconds",
            limit.as_secs()
        )
    };
    let opened = tokio::time::timeout(timeouts.refresh, async {
        let mut snapshot = state
            .database
            .snapshot()
            .await
            .map_err(|error| error.to_string())?;
        let revision = snapshot
            .revision()
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>((snapshot, revision))
    })
    .await;
    let (mut snapshot, revision) = opened.map_err(|_| timed_out(timeouts.refresh))??;
    let stale = state.deployed.is_stale(&revision);
    let limit = if stale {
        timeouts.classify
    } else {
        timeouts.refresh
    };
    let pass = tokio::time::timeout(limit, async {
        if stale {
            reclassify(&mut snapshot, state.deployment, revision)
                .await
                .map(Some)
        } else {
            state.deployed.load_rows(&mut snapshot).await.map(|()| None)
        }
    })
    .await;
    // An abandoned pass drops its snapshot unfinished, rolling it back.
    let pass = pass.map_err(|_| timed_out(limit))?;
    let finished = snapshot.finish().await;
    let pass = pass?;
    finished.map_err(|error| error.to_string())?;
    Ok(pass.map(|(deployed, estate)| {
        state.deployed = deployed;
        estate
    }))
}

/// Classifies the snapshot at `revision`, reads its deployed rows and builds
/// the estate map, without touching the last classification.
async fn reclassify(
    snapshot: &mut DatabaseSnapshot,
    rule: DeploymentRule,
    revision: inventory_read::pg::Revision,
) -> Result<(Deployed, WorkerEvent), String> {
    let mut deployed = Deployed::classify(snapshot, rule, revision).await?;
    deployed.load_rows(snapshot).await?;
    let (estate, error) = deployed.estate(snapshot).await;
    Ok((deployed, WorkerEvent::Estate { estate, error }))
}

/// Up to one page of deployed rows matching `filter`, starting at `offset`,
/// with the number matching and the offset of the next page.
pub(super) fn page_of(
    deployed: &Deployed,
    filter: &Filter,
    offset: usize,
) -> (Vec<Row>, u64, Option<usize>) {
    let mut rows = Vec::new();
    let mut matching = 0_usize;
    for row in deployed.matching(filter) {
        if matching >= offset && rows.len() < PAGE_LIMIT {
            rows.push(row.clone());
        }
        matching = matching.saturating_add(1);
    }
    let end = offset.saturating_add(rows.len());
    let total = u64::try_from(matching).unwrap_or(u64::MAX);
    (rows, total, (end < matching).then_some(end))
}

/// Answers with the page after the one the last refresh or load-more sent for
/// `filter`. Stale requests (other filter or exhausted pages) are answered with
/// an error and never advance the page.
pub(super) fn load_more(state: &mut WorkerState, filter: Filter) -> WorkerEvent {
    let offset = match (state.page.next, state.page.filter == filter) {
        (Some(offset), true) => offset,
        _ => {
            return WorkerEvent::PageMore {
                filter,
                rows: Vec::new(),
                has_more: false,
                error: Some("inventory page changed; no further rows for this filter".to_owned()),
            };
        }
    };
    let (rows, _, next) = page_of(&state.deployed, &filter, offset);
    state.page.next = next;
    WorkerEvent::PageMore {
        filter,
        rows,
        has_more: next.is_some(),
        error: None,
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
