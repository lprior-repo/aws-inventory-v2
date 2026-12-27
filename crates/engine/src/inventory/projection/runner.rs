#[path = "runner/rebuild.rs"]
mod rebuild;
#[path = "runner/tag_pages.rs"]
mod tag_pages;
#[path = "runner/tags.rs"]
mod tags;
#[cfg(test)]
#[path = "runner/tests.rs"]
mod tests;
use crate::inventory::{
    MAX_PROJECTION_BATCH as MAX_BATCH, PendingProjection, ProjectionAck, ProjectionDelivery,
    ProjectionIdentity, ProjectionSnapshotRead, ProjectionStore, StoreError,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::inventory::ResourceKey;
use inventory_graph::{EdgeRow, GraphBackend, GraphError, NodeRow, Provenance};
use rebuild::*;
use tags::project_tags;
use thiserror::Error;

const MAX_REBUILD_PAGES: usize = 10_000;
const PROJECTION_FANOUT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectionReport {
    pub acknowledged: u64,
    pub pending: u64,
    pub offline: bool,
    pub rebuild_incomplete: bool,
}

#[derive(Debug, Error)]
pub enum ProjectionError {
    #[error("projection storage failed: {0}")]
    Store(#[from] StoreError),
    #[error("projection query is invalid or exceeds its bound")]
    Query,
    #[error("projection graph name or batch limit is invalid")]
    InvalidConfiguration,
    #[error("another projector owns this inventory database")]
    DeliveryBusy,
    #[error("projection delivery ownership was superseded")]
    OwnershipLost,
}

impl From<GraphError> for ProjectionError {
    fn from(error: GraphError) -> Self {
        match error {
            GraphError::OwnershipLost => Self::OwnershipLost,
            _ => Self::Query,
        }
    }
}

pub fn run_projection<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    graph: &G,
    batch_limit: u16,
) -> impl Future<Output = Result<ProjectionReport, ProjectionError>> + Send {
    let configuration = match graph.target_identity() {
        Some((endpoint, name)) => validate(name, endpoint, batch_limit),
        None => validate("inventory", "", batch_limit),
    };
    async move {
        configuration?;
        let ownership = store
            .acquire_projection_delivery()
            .await
            .map_err(delivery_error)?;
        let result = run_owned_projection(store, graph, batch_limit, ownership.generation()).await;
        let released = ownership.release().await.map_err(delivery_error);
        settle(result, released)
    }
}

fn settle<T>(
    result: Result<T, ProjectionError>,
    released: Result<(), ProjectionError>,
) -> Result<T, ProjectionError> {
    match (result, released) {
        (result, Ok(())) => result,
        (Ok(_), Err(release)) => Err(release),
        (Err(primary), Err(release)) => {
            tracing::error!(error = %release, "projection delivery release failed after a projection error");
            Err(primary)
        }
    }
}

async fn run_owned_projection<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    graph: &G,
    batch_limit: u16,
    generation: i64,
) -> Result<ProjectionReport, ProjectionError> {
    let state = store.projection_state().await?;
    if destination_needs_rebuild(store, graph, state.pending).await? {
        store.mark_projection_rebuild_required().await?;
        return Ok(report(state.pending, 0, false, true));
    }
    if state.pending == 0 {
        return Ok(report(0, 0, false, false));
    }
    if let Err(error) = graph.claim_projection(generation).await {
        return failed_delivery(store, error, 0).await;
    }
    deliver_batch(store, graph, batch_limit).await
}

/// A changed destination may only be fed by a full rebuild: deltas computed for
/// the previous destination would leave the new graph incomplete. The check runs
/// before any delivery regardless of the pending count, and the new identity is
/// only recorded alongside acknowledgement after a queued rebuild was delivered.
async fn destination_needs_rebuild<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    backend: &G,
    pending: u64,
) -> Result<bool, StoreError> {
    let stored = store.read_projection_identity().await?;
    let changed = stored
        .zip(backend.target_identity())
        .is_some_and(|(identity, (endpoint, graph))| identity.differs(endpoint, graph));
    if !changed || pending == 0 {
        return Ok(changed);
    }
    let head = store.drain_projection(1).await?;
    Ok(!head.first().is_some_and(|entry| entry.full_rebuild))
}

async fn deliver_batch<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    batch_limit: u16,
) -> Result<ProjectionReport, ProjectionError> {
    let pending = store.drain_projection(batch_limit).await?;
    if pending.is_empty() {
        return pending_report(store, 0, false, false).await;
    }
    let rebuild = pending.iter().find(|entry| entry.full_rebuild);
    let has_rebuild = rebuild.is_some();
    let acknowledged = if let Some(entry) = rebuild {
        match rebuild_graph(store, client, entry, batch_limit).await {
            Ok(Some(acknowledged)) => acknowledged,
            Ok(None) => return pending_report(store, 0, false, true).await,
            Err(EntryError::Offline) => return pending_report(store, 0, true, false).await,
            Err(EntryError::Projection(error)) => return Err(error),
            Err(EntryError::Store(error)) => return Err(ProjectionError::Store(error)),
        }
    } else {
        0
    };
    let report = deliver_entries(store, client, pending, batch_limit, acknowledged).await?;
    if !has_rebuild && report.acknowledged > 0 {
        persist_identity(store, client).await?;
    }
    Ok(report)
}

async fn deliver_entries<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    pending: Vec<PendingProjection>,
    batch_limit: u16,
    acknowledged: u64,
) -> Result<ProjectionReport, ProjectionError> {
    // Preserve graph order. A failed entry and its suffix must remain replayable.
    // A crash before the single commit replays at most one bounded drain.
    let mut sent = Vec::with_capacity(pending.len());
    let result = deliver_groups(store, client, &pending, batch_limit, &mut sent).await;
    let applied = store.ack_projection_batch(&sent).await?;
    let offline = match result {
        Ok(()) => false,
        Err(EntryError::Offline) => true,
        Err(EntryError::Projection(error)) => return Err(error),
        Err(EntryError::Store(error)) => return Err(ProjectionError::Store(error)),
    };
    pending_report(store, acknowledged.saturating_add(applied), offline, false).await
}

async fn deliver_groups<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    pending: &[PendingProjection],
    batch_limit: u16,
    sent: &mut Vec<ProjectionAck>,
) -> Result<(), EntryError> {
    for group in pending.chunks(inventory_graph::MAX_ISOLATED_NODES) {
        if try_create_group(store, client, group).await? {
            for entry in group {
                let key = entry
                    .key
                    .clone()
                    .ok_or(ProjectionError::InvalidConfiguration)?;
                sent.push(ProjectionAck::new(key, entry.revision)?);
            }
        } else {
            for window in group.chunks(PROJECTION_FANOUT) {
                deliver_window(store, client, window, batch_limit, sent).await?;
            }
        }
    }
    Ok(())
}

/// Fresh, unrelated nodes can be inserted together. No lookahead may cross
/// a delete, a rebuild, a missing resource, or an entry needing reconciliation.
async fn try_create_group<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    entries: &[PendingProjection],
) -> Result<bool, EntryError> {
    if entries.len() < 2
        || entries
            .iter()
            .any(|e| e.deleted || e.full_rebuild || e.revision < 1)
    {
        return Ok(false);
    }
    let keys = entries
        .iter()
        .map(|entry| {
            entry
                .key
                .as_ref()
                .ok_or(ProjectionError::InvalidConfiguration)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let resources = store.isolated_resources(&keys).await?;
    if resources.is_empty() {
        return Ok(false);
    }
    if resources.len() != keys.len() || resources.iter().zip(keys).any(|(row, key)| &row.key != key)
    {
        return Err(ProjectionError::Query.into());
    }
    let nodes = resources.into_iter().map(node_row).collect::<Vec<_>>();
    client
        .try_create_isolated(&nodes)
        .await
        .map_err(entry_graph_error)
}

struct CheckedEntry {
    index: usize,
    key: ResourceKey,
    revision: i64,
    deleted: bool,
}

async fn deliver_window<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    entries: &[PendingProjection],
    batch_limit: u16,
    sent: &mut Vec<ProjectionAck>,
) -> Result<(), EntryError> {
    let targets: Vec<_> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| !entry.full_rebuild)
        .map(|(index, entry)| (index, entry.clone()))
        .collect();
    let mut reads = stream::iter(targets)
        .map(|(index, entry)| async move { (index, check_entry(store, index, entry).await) })
        .buffer_unordered(PROJECTION_FANOUT)
        .collect::<Vec<_>>()
        .await;
    reads.sort_by_key(|(index, _)| *index);
    let mut checked = Vec::with_capacity(reads.len());
    let mut read_error = None;
    for (_, result) in reads {
        match result {
            Ok(entry) if read_error.is_none() => checked.push(entry),
            Ok(_) => {}
            Err(error) if read_error.is_none() => read_error = Some(error),
            Err(_) => {}
        }
    }

    let mut writes = stream::iter(checked)
        .map(|entry| async move { deliver_checked(store, client, entry, batch_limit).await })
        .buffer_unordered(PROJECTION_FANOUT)
        .collect::<Vec<_>>()
        .await;
    writes.sort_by_key(|(index, _)| *index);
    let mut write_error = None;
    for (_, result) in writes {
        match result {
            Ok(ack) if write_error.is_none() => sent.push(ack),
            Ok(_) => {}
            Err(error) if write_error.is_none() => write_error = Some(error),
            Err(_) => {}
        }
    }
    match write_error.or(read_error) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

async fn check_entry<S: ProjectionStore>(
    store: &S,
    index: usize,
    entry: PendingProjection,
) -> Result<CheckedEntry, EntryError> {
    let key = entry.key.ok_or(EntryError::Projection(
        ProjectionError::InvalidConfiguration,
    ))?;
    if !entry.deleted {
        let mut snapshot = store.begin_projection_snapshot().await?;
        snapshot.resource(&key).await?;
        snapshot.finish().await?;
    }
    Ok(CheckedEntry {
        index,
        key,
        revision: entry.revision,
        deleted: entry.deleted,
    })
}

async fn deliver_checked<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    entry: CheckedEntry,
    batch_limit: u16,
) -> (usize, Result<ProjectionAck, EntryError>) {
    let CheckedEntry {
        index,
        key,
        revision,
        deleted,
    } = entry;
    let result = write_entry(store, client, &key, deleted, batch_limit)
        .await
        .and_then(|()| ProjectionAck::new(key, revision).map_err(EntryError::from));
    (index, result)
}

async fn write_entry<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    key: &ResourceKey,
    deleted: bool,
    batch_limit: u16,
) -> Result<(), EntryError> {
    if deleted {
        return client.delete_node(key).await.map_err(entry_graph_error);
    }
    let mut snapshot = store.begin_projection_snapshot().await?;
    let Some(resource) = snapshot.resource(key).await? else {
        snapshot.finish().await?;
        return client.delete_node(key).await.map_err(entry_graph_error);
    };
    client
        .upsert_node(&node_row(resource))
        .await
        .map_err(entry_graph_error)?;
    client.clear_tags(key).await.map_err(entry_graph_error)?;
    project_tags(&mut snapshot, client, key, batch_limit).await?;
    deliver_incident_edges(&mut snapshot, client, key, batch_limit).await?;
    snapshot.finish().await?;
    Ok(())
}

async fn deliver_incident_edges<G: GraphBackend>(
    snapshot: &mut impl ProjectionSnapshotRead,
    client: &G,
    key: &ResourceKey,
    batch_limit: u16,
) -> Result<(), EntryError> {
    let pages = stream::try_unfold(
        (snapshot, None, MAX_REBUILD_PAGES, false),
        |(snapshot, cursor, remaining, done)| async move {
            if done {
                return Ok(None);
            }
            let remaining = remaining.checked_sub(1).ok_or(ProjectionError::Query)?;
            let page = snapshot.edges_for(key, cursor, batch_limit).await?;
            let done = page.next.is_none();
            Ok::<_, EntryError>(Some((page.edges, (snapshot, page.next, remaining, done))))
        },
    )
    .map_ok(|page| {
        stream::iter(page.into_iter().map(move |edge| {
            if &edge.from != key && &edge.to != key {
                return Err(GraphError::UnrelatedEdge.into());
            }
            Ok::<_, EntryError>(EdgeRow {
                from: edge.from,
                to: edge.to,
                relation: edge.relation,
                provenance: Provenance::parse(&edge.source)?,
            })
        }))
    })
    .try_flatten()
    .try_chunks(inventory_graph::MAX_EDGES)
    .map_err(|error| error.1);
    client.replace_edges_paged(key, pages).await
}

async fn persist_identity<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    backend: &G,
) -> Result<(), StoreError> {
    if let Some((endpoint, graph)) = backend.target_identity() {
        store
            .write_projection_identity(&ProjectionIdentity {
                endpoint: endpoint.to_owned(),
                graph: graph.to_owned(),
            })
            .await?;
    }
    Ok(())
}

fn node_row(resource: crate::inventory::ProjectionResource) -> NodeRow {
    NodeRow {
        key: resource.key,
        name: resource.name,
        content_hash: resource.content_hash,
    }
}

fn delivery_error(error: StoreError) -> ProjectionError {
    match error {
        StoreError::DeliveryBusy => ProjectionError::DeliveryBusy,
        error => ProjectionError::Store(error),
    }
}
