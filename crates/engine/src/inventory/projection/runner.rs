mod plan;
use plan::Step;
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
use rebuild::{EntryError, entry_graph_error, rebuild_graph, validate};
use tags::project_tags;
use thiserror::Error;

const MAX_REBUILD_PAGES: usize = 10_000;
/// In-flight resource deliveries. FalkorDB admits 16 concurrent commands;
/// delivering one resource at a time made a 25k-row outbox a serial round trip.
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
        if matches!(error, GraphError::OwnershipLost) {
            Self::OwnershipLost
        } else {
            Self::Query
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
        (matched_result, Ok(())) => matched_result,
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
    let pending = store.projection_state().await?.pending;
    let stored = store.read_projection_identity().await?;
    let mut step = Step::start(pending, stored.as_ref(), graph.target_identity());
    loop {
        step = match step {
            Step::InspectHead => Step::head(&store.drain_projection(1).await?),
            Step::MarkRebuild => {
                store.mark_projection_rebuild_required().await?;
                return Ok(plan::Outcome::Incomplete.report(pending));
            }
            Step::Idle => return Ok(plan::Outcome::Complete.report(pending)),
            Step::Claim => Step::claimed(graph.claim_projection(generation).await)?,
            Step::Drain => Step::batch(store.drain_projection(batch_limit).await?),
            Step::Rebuild(marker, entries) => Step::rebuilt(
                entries,
                rebuild_graph(store, graph, &marker, batch_limit).await,
            )?,
            Step::Deliver(entries, rebuilt) => {
                let mut sent = Vec::with_capacity(entries.len());
                let result = deliver_groups(store, graph, &entries, batch_limit, &mut sent).await;
                let applied = store.ack_projection_batch(&sent).await?;
                Step::delivered(rebuilt, applied, result)?
            }
            Step::Refresh(outcome, persist) => {
                return finish_projection(store, graph, outcome, persist).await;
            }
        };
    }
}

async fn finish_projection<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    graph: &G,
    outcome: plan::Outcome,
    persist: bool,
) -> Result<ProjectionReport, ProjectionError> {
    let report = outcome.report(store.projection_state().await?.pending);
    if persist {
        persist_identity(store, graph).await?;
    }
    Ok(report)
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
            acknowledge_group(group, sent)?;
        } else {
            deliver_group(store, client, group, batch_limit, sent).await?;
        }
    }
    Ok(())
}

fn acknowledge_group(
    group: &[PendingProjection],
    sent: &mut Vec<ProjectionAck>,
) -> Result<(), EntryError> {
    for entry in group {
        let key = entry
            .key
            .clone()
            .ok_or(ProjectionError::InvalidConfiguration)?;
        sent.push(ProjectionAck::new(key, entry.revision)?);
    }
    Ok(())
}

async fn deliver_group<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    group: &[PendingProjection],
    batch_limit: u16,
    sent: &mut Vec<ProjectionAck>,
) -> Result<(), EntryError> {
    // Deliver each resource concurrently so a large outbox is not a
    // serial round trip; results are restored to graph order before
    // acknowledgement so a failed entry and its suffix stay replayable.
    let mut targets = Vec::with_capacity(group.len());
    for (index, entry) in group.iter().enumerate() {
        if !entry.full_rebuild {
            targets.push((index, entry.clone()));
        }
    }
    let mut deliveries = stream::iter(targets)
        .map(|(index, entry)| async move {
            (
                index,
                deliver_entry(store, client, entry, batch_limit).await,
            )
        })
        .buffer_unordered(PROJECTION_FANOUT)
        .collect::<Vec<_>>()
        .await;
    deliveries.sort_by_key(|(index, _)| *index);
    for (_, delivery) in deliveries {
        sent.push(delivery?);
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
    let Some(keys) = plan::isolated_keys(entries)? else {
        return Ok(false);
    };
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

async fn deliver_entry<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    entry: PendingProjection,
    batch_limit: u16,
) -> Result<ProjectionAck, EntryError> {
    let key = entry.key.ok_or(EntryError::Projection(
        ProjectionError::InvalidConfiguration,
    ))?;
    if entry.deleted {
        client.delete_node(&key).await.map_err(entry_graph_error)?;
    } else {
        deliver_resource(store, client, &key, batch_limit).await?;
    }
    Ok(ProjectionAck::new(key, entry.revision)?)
}

async fn deliver_resource<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    key: &ResourceKey,
    batch_limit: u16,
) -> Result<(), EntryError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resource = snapshot.resource(key).await?;
    let Some(present_resource) = resource else {
        snapshot.finish().await?;
        return client.delete_node(key).await.map_err(entry_graph_error);
    };
    client
        .upsert_node(&node_row(present_resource))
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
        |(item_snapshot, cursor, remaining, done)| async move {
            if done {
                return Ok(None);
            }
            let resolved_remaining = remaining.checked_sub(1).ok_or(ProjectionError::Query)?;
            let page = item_snapshot.edges_for(key, cursor, batch_limit).await?;
            let next_done = page.next.is_none();
            Ok::<_, EntryError>(Some((
                page.edges,
                (item_snapshot, page.next, resolved_remaining, next_done),
            )))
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
    if matches!(error, StoreError::DeliveryBusy) {
        ProjectionError::DeliveryBusy
    } else {
        ProjectionError::Store(error)
    }
}
