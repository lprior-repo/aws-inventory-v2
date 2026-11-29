use inventory_core::inventory::ResourceKey;
use inventory_engine::inventory::{
    PgStore, ProjectionEdgeCursor, ProjectionEdgePage, ProjectionResource, ProjectionSnapshotRead,
    ProjectionStore, StoreError,
};

pub async fn projection_resources(
    store: &PgStore,
    after: Option<ResourceKey>,
    limit: u16,
) -> Result<Vec<ProjectionResource>, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resources = snapshot.resources(after, limit).await?;
    snapshot.finish().await?;
    Ok(resources)
}

pub async fn projection_resource(
    store: &PgStore,
    key: &ResourceKey,
) -> Result<Option<ProjectionResource>, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resource = snapshot.resource(key).await?;
    snapshot.finish().await?;
    Ok(resource)
}

pub async fn projection_edges(
    store: &PgStore,
    after: Option<ProjectionEdgeCursor>,
    limit: u16,
) -> Result<ProjectionEdgePage, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let edges = snapshot.edges(after, limit).await?;
    snapshot.finish().await?;
    Ok(edges)
}

pub async fn projection_edges_for(
    store: &PgStore,
    key: &ResourceKey,
    after: Option<ProjectionEdgeCursor>,
    limit: u16,
) -> Result<ProjectionEdgePage, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let edges = snapshot.edges_for(key, after, limit).await?;
    snapshot.finish().await?;
    Ok(edges)
}
