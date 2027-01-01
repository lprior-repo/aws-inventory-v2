use super::{
    Error, GraphBackend, GraphError, MAX_BATCH, PendingProjection, ProjectionAck, ProjectionError,
    ProjectionIdentity, ProjectionSnapshotRead, ProjectionStore, StoreError,
    deliver_incident_edges, node_row, project_tags, stream,
};
use futures_util::TryStreamExt;

pub(super) fn validate(graph: &str, endpoint: &str, limit: u16) -> Result<(), ProjectionError> {
    let valid_graph = !graph.is_empty()
        && graph.len() <= 128
        && graph
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if !valid_graph || endpoint.len() > 4096 || limit == 0 || limit > MAX_BATCH {
        return Err(ProjectionError::InvalidConfiguration);
    }
    Ok(())
}

pub(super) fn entry_graph_error(error: GraphError) -> EntryError {
    if matches!(error, GraphError::Transport(_) | GraphError::Timeout) {
        EntryError::Offline
    } else {
        EntryError::Projection(error.into())
    }
}

#[derive(Debug, Error)]
pub(super) enum EntryError {
    #[error("graph backend is unavailable")]
    Offline,
    #[error(transparent)]
    Projection(#[from] ProjectionError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<GraphError> for EntryError {
    fn from(error: GraphError) -> Self {
        entry_graph_error(error)
    }
}

pub(super) async fn rebuild_graph<S: ProjectionStore, G: GraphBackend>(
    store: &S,
    client: &G,
    marker: &PendingProjection,
    batch_limit: u16,
) -> Result<Option<u64>, EntryError> {
    client.clear().await?;
    let mut snapshot = store.begin_projection_snapshot().await?;
    let nodes_done =
        rebuild_resources(&mut snapshot, client, batch_limit, RebuildPass::Nodes).await?;
    let edges_done = if nodes_done {
        rebuild_resources(&mut snapshot, client, batch_limit, RebuildPass::Edges).await?
    } else {
        false
    };
    snapshot.finish().await?;
    if !nodes_done || !edges_done {
        return Ok(None);
    }
    let acknowledged = match client.target_identity() {
        Some((endpoint, graph)) => {
            let identity = ProjectionIdentity {
                endpoint: endpoint.to_owned(),
                graph: graph.to_owned(),
            };
            store
                .ack_projection_rebuild(marker.revision, &identity)
                .await?
        }
        None => {
            store
                .ack_projection(ProjectionAck::full_rebuild(marker.revision)?)
                .await?
        }
    };
    Ok(Some(acknowledged))
}

#[derive(Clone, Copy)]
pub(super) enum RebuildPass {
    Nodes,
    Edges,
}

pub(super) async fn rebuild_resources<G: GraphBackend>(
    snapshot: &mut impl ProjectionSnapshotRead,
    client: &G,
    limit: u16,
    pass: RebuildPass,
) -> Result<bool, EntryError> {
    let mut after = None;
    loop {
        let page = snapshot.resources(after, limit).await?;
        let done = page.len() < usize::from(limit);
        after = page.last().map(|resource| resource.key.clone());
        project_resources(snapshot, client, page, limit, pass).await?;
        if done {
            return Ok(true);
        }
    }
}

async fn project_resources<G: GraphBackend>(
    snapshot: &mut impl ProjectionSnapshotRead,
    client: &G,
    page: Vec<crate::inventory::ProjectionResource>,
    limit: u16,
    pass: RebuildPass,
) -> Result<(), EntryError> {
    stream::iter(page.into_iter().map(Ok::<_, EntryError>))
        .try_fold(snapshot, |item_snapshot, resource| async move {
            match pass {
                RebuildPass::Nodes => {
                    let key = resource.key.clone();
                    client.upsert_node(&node_row(resource)).await?;
                    project_tags(item_snapshot, client, &key, limit).await?;
                }
                RebuildPass::Edges => {
                    deliver_incident_edges(item_snapshot, client, &resource.key, limit).await?;
                }
            }
            Ok(item_snapshot)
        })
        .await?;
    Ok(())
}
