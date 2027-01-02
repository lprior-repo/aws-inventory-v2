use crate::ViewError;

use inventory_core::inventory::ResourceKey;
use inventory_read::model::{
    DatabaseCounts, EdgePage, EdgePageRequest, GraphNode, LodSummary, PageRequest, ResourceFilter,
    ResourcePage, ResourceRow, ResourceRowPage, ResourceRowSlice, ScopeFreshnessQuery,
    ScopeFreshnessReport, StoredResource,
};
use inventory_read::model::{EdgeDirection, GraphEdge};
use inventory_read::{ScanProgress, StoreError, pg};

pub struct Database {
    inner: pg::Database,
}

pub struct DatabaseSnapshot {
    inner: pg::Snapshot,
}

impl Database {
    pub async fn open(target: &str) -> Result<Self, ViewError> {
        let inner = pg::Database::open(target).await?;
        Ok(Self { inner })
    }

    pub async fn open_refresh_session(target: &str) -> Result<Self, ViewError> {
        let inner =
            pg::Database::open_configured(target, 1, std::time::Duration::from_secs(30)).await?;
        Ok(Self { inner })
    }

    pub async fn open_topology(
        target: &str,
        timeout: std::time::Duration,
    ) -> Result<Self, ViewError> {
        let inner = pg::Database::open_topology(target, timeout).await?;
        Ok(Self { inner })
    }

    pub async fn snapshot(&self) -> Result<DatabaseSnapshot, ViewError> {
        let inner = self.inner.snapshot().await?;
        Ok(DatabaseSnapshot { inner })
    }

    pub async fn scope_freshness(
        &self,
        now_ms: i64,
        limit: usize,
    ) -> Result<ScopeFreshnessReport, ViewError> {
        self.read(async |snapshot| snapshot.scope_freshness(now_ms, limit).await)
            .await
    }
    async fn read<T>(
        &self,
        query: impl AsyncFnOnce(&mut pg::Snapshot) -> Result<T, StoreError>,
    ) -> Result<T, ViewError> {
        let mut snapshot = self.inner.snapshot().await?;
        let result = query(&mut snapshot).await;
        let finish = snapshot.finish().await;
        let value = result?;
        finish?;
        Ok(value)
    }
}

impl DatabaseSnapshot {
    pub async fn finish(self) -> Result<(), ViewError> {
        Ok(self.inner.finish().await?)
    }

    pub async fn visit_records_bounded<E: std::fmt::Debug>(
        &mut self,
        batch: usize,
        bounds: &pg::RecordVisitBounds,
        visit: impl FnMut(pg::RecordRef<'_>) -> Result<(), E>,
    ) -> Result<u64, pg::RecordVisitError<E>> {
        self.inner.visit_records_bounded(batch, bounds, visit).await
    }
}

macro_rules! snapshot_queries {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $result:ty;)+) => {
        impl DatabaseSnapshot {
            $(pub async fn $name(&mut self, $($arg: $ty),*) -> Result<$result, ViewError> {
                Ok(self.inner.$name($($arg),*).await?)
            })+
        }
    };
}

macro_rules! shared_queries {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $result:ty;)+) => {
        snapshot_queries! { $($name($($arg: $ty),*) -> $result;)+ }
        impl Database {
            $(pub async fn $name(&self, $($arg: $ty),*) -> Result<$result, ViewError> {
                self.read(async |snapshot| snapshot.$name($($arg),*).await).await
            })+
        }
    };
}

shared_queries! {
    counts() -> DatabaseCounts;
    page(filter: &ResourceFilter, request: PageRequest) -> ResourcePage;
    page_rows(filter: &ResourceFilter, request: PageRequest) -> ResourceRowPage;
    detail(node: &GraphNode) -> Option<StoredResource>;
    edges_page(node: &GraphNode, request: EdgePageRequest) -> EdgePage;
    lod_summary() -> LodSummary;
    reviewed_catalog() -> Option<Vec<u8>>;
    stored_kinds() -> Vec<String>;
}

snapshot_queries! {
    edge_frontier(nodes: &[GraphNode], limit: usize, direction: EdgeDirection) -> Vec<(Vec<GraphEdge>, bool)>;
    page_row_slice(filter: &ResourceFilter, request: PageRequest) -> ResourceRowSlice;
    rows_for_keys(keys: &[ResourceKey]) -> Vec<ResourceRow>;
    inactive_task_definitions(keys: &[ResourceKey]) -> Vec<pg::InactiveTaskDefinition>;
    cache_generation() -> Option<pg::SnapshotGeneration>;
    revision() -> pg::Revision;
    latest_scope_outcomes(filter: &pg::ScopeOutcomeFilter<'_>, after: Option<&[u8]>, limit: usize) -> pg::ScopeOutcomePage;
    visit_records(batch: usize, visit: impl FnMut(pg::RecordRef<'_>)) -> u64;
    visit_records_where(batch: usize, include: impl Fn(&str) -> bool, visit: impl FnMut(pg::RecordRef<'_>)) -> u64;
    visit_parent_links(batch: usize, visit: impl FnMut(&pg::ParentLink) -> bool) -> ();
    visit_edges(batch: usize, visit: impl FnMut(&GraphEdge) -> bool) -> ();
    unresolved_reference_count() -> u64;
    outgoing_edges(node: &GraphNode, limit: usize) -> (Vec<GraphEdge>, bool);
    outgoing_edges_bounded(node: &GraphNode, limit: usize) -> (Vec<GraphEdge>, bool);
    incoming_edges(node: &GraphNode, limit: usize) -> (Vec<GraphEdge>, bool);
    incoming_edges_bounded(node: &GraphNode, limit: usize) -> (Vec<GraphEdge>, bool);
    scope_freshness_matching_before(
        now_ms: i64, limit: usize, query: &ScopeFreshnessQuery, before_ms: Option<i64>
    ) -> ScopeFreshnessReport;
    scope_freshness_matching(now_ms: i64, limit: usize, query: &ScopeFreshnessQuery) -> ScopeFreshnessReport;
    scan_progress() -> Option<ScanProgress>;
}
