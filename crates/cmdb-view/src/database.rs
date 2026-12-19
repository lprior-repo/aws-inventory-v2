use crate::ViewError;

use inventory_core::inventory::ResourceKey;
use inventory_read::model::{
    DatabaseCounts, EdgePage, EdgePageRequest, GraphNode, LodSummary, PageRequest, ResourceFilter,
    ResourcePage, ResourceRow, ResourceRowPage, ResourceRowSlice, ScopeFreshnessQuery,
    ScopeFreshnessReport, StoredResource,
};
use inventory_read::model::{EdgeDirection, GraphEdge};
use inventory_read::{StoreError, pg};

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

    /// A serial refresh worker reuses one backend between snapshots. This
    /// preserves session-scoped cache keys while SQLx releases a transaction.
    pub async fn open_refresh_session(target: &str) -> Result<Self, ViewError> {
        let inner =
            pg::Database::open_configured(target, 1, std::time::Duration::from_secs(30)).await?;
        Ok(Self { inner })
    }

    /// Open a single-connection topology session with bounded statements.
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

    pub async fn counts(&self) -> Result<DatabaseCounts, ViewError> {
        self.read(async |snapshot| snapshot.counts().await).await
    }

    pub async fn page(
        &self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourcePage, ViewError> {
        self.read(async |snapshot| snapshot.page(filter, request).await)
            .await
    }

    pub async fn page_rows(
        &self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowPage, ViewError> {
        self.read(async |snapshot| snapshot.page_rows(filter, request).await)
            .await
    }

    pub async fn detail(&self, node: &GraphNode) -> Result<Option<StoredResource>, ViewError> {
        self.read(async |snapshot| snapshot.detail(node).await)
            .await
    }

    pub async fn edges_page(
        &self,
        node: &GraphNode,
        request: EdgePageRequest,
    ) -> Result<EdgePage, ViewError> {
        self.read(async |snapshot| snapshot.edges_page(node, request).await)
            .await
    }

    pub async fn lod_summary(&self) -> Result<LodSummary, ViewError> {
        self.read(async |snapshot| snapshot.lod_summary().await)
            .await
    }

    /// Reviewed catalog bytes verified against the stored digest; `None` when absent.
    pub async fn reviewed_catalog(&self) -> Result<Option<Vec<u8>>, ViewError> {
        self.read(async |snapshot| snapshot.reviewed_catalog().await)
            .await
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
        let result = query(&mut snapshot).await?;
        snapshot.finish().await?;
        Ok(result)
    }
}

impl DatabaseSnapshot {
    /// One ordered page and truncation flag for every input, including missing
    /// and repeated nodes. Accepts up to 16 nodes with up to 100 edges each.
    pub async fn edge_frontier(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> Result<Vec<(Vec<GraphEdge>, bool)>, ViewError> {
        Ok(self.inner.edge_frontier(nodes, limit, direction).await?)
    }

    pub async fn finish(self) -> Result<(), ViewError> {
        Ok(self.inner.finish().await?)
    }

    pub async fn counts(&mut self) -> Result<DatabaseCounts, ViewError> {
        Ok(self.inner.counts().await?)
    }

    pub async fn page(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourcePage, ViewError> {
        Ok(self.inner.page(filter, request).await?)
    }

    pub async fn page_rows(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowPage, ViewError> {
        Ok(self.inner.page_rows(filter, request).await?)
    }

    pub async fn page_row_slice(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowSlice, ViewError> {
        Ok(self.inner.page_row_slice(filter, request).await?)
    }

    /// Returns metadata and record sizes for the requested keys in input order.
    ///
    /// # Errors
    /// Returns a read error for oversized requests, missing record headers, or query failures.
    pub async fn rows_for_keys(
        &mut self,
        keys: &[ResourceKey],
    ) -> Result<Vec<ResourceRow>, ViewError> {
        Ok(self.inner.rows_for_keys(keys).await?)
    }

    pub async fn detail(&mut self, node: &GraphNode) -> Result<Option<StoredResource>, ViewError> {
        Ok(self.inner.detail(node).await?)
    }

    /// Reviewed catalog bytes verified against the stored digest; `None` when absent.
    pub async fn reviewed_catalog(&mut self) -> Result<Option<Vec<u8>>, ViewError> {
        Ok(self.inner.reviewed_catalog().await?)
    }

    /// An exact session-local cache key, or None when a full reload is required.
    pub async fn cache_generation(&mut self) -> Result<Option<pg::SnapshotGeneration>, ViewError> {
        Ok(self.inner.cache_generation().await?)
    }

    /// Revision of the stored resources and reviewed catalog; it changes
    /// whenever a resource is added, removed or rewritten or the catalog is replaced.
    pub async fn revision(&mut self) -> Result<pg::Revision, ViewError> {
        Ok(self.inner.revision().await?)
    }

    /// Visits every stored record kind by kind in key order, holding at most
    /// `batch` record bodies at a time. Returns the number visited.
    pub async fn visit_records(
        &mut self,
        batch: usize,
        visit: impl FnMut(pg::RecordRef<'_>),
    ) -> Result<u64, ViewError> {
        Ok(self.inner.visit_records(batch, visit).await?)
    }

    pub async fn visit_records_bounded<E: std::fmt::Debug>(
        &mut self,
        batch: usize,
        max_rows: usize,
        max_bytes: usize,
        max_record_bytes: usize,
        visit: impl FnMut(pg::RecordRef<'_>) -> Result<(), E>,
    ) -> Result<u64, pg::RecordVisitError<E>> {
        self.inner
            .visit_records_bounded(batch, max_rows, max_bytes, max_record_bytes, visit)
            .await
    }

    /// [`Self::visit_records`] over only the kinds `include` accepts.
    pub async fn visit_records_where(
        &mut self,
        batch: usize,
        include: impl Fn(&str) -> bool,
        visit: impl FnMut(pg::RecordRef<'_>),
    ) -> Result<u64, ViewError> {
        Ok(self
            .inner
            .visit_records_where(batch, include, visit)
            .await?)
    }

    /// Visits every distinct containment link between two different resources
    /// in keyset batches of `batch`; `visit` returns `false` to stop.
    pub async fn visit_parent_links(
        &mut self,
        batch: usize,
        visit: impl FnMut(&pg::ParentLink) -> bool,
    ) -> Result<(), ViewError> {
        Ok(self.inner.visit_parent_links(batch, visit).await?)
    }

    /// Visits every stored relationship between two different resources in
    /// keyset batches of `batch`; `visit` returns `false` to stop.
    pub async fn visit_edges(
        &mut self,
        batch: usize,
        visit: impl FnMut(&GraphEdge) -> bool,
    ) -> Result<(), ViewError> {
        Ok(self.inner.visit_edges(batch, visit).await?)
    }

    pub async fn outgoing_edges(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), ViewError> {
        Ok(self.inner.outgoing_edges(node, limit).await?)
    }

    /// Bounded endpoint prefix used by the PostgreSQL graph fallback.
    pub async fn outgoing_edges_bounded(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), ViewError> {
        Ok(self.inner.outgoing_edges_bounded(node, limit).await?)
    }

    /// Reads a bounded set of incoming relationships without counting the
    /// full set. Returned edges retain their stored from/to direction.
    pub async fn incoming_edges(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), ViewError> {
        Ok(self.inner.incoming_edges(node, limit).await?)
    }

    /// Bounded incoming endpoint prefix used by the PostgreSQL graph fallback.
    pub async fn incoming_edges_bounded(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), ViewError> {
        Ok(self.inner.incoming_edges_bounded(node, limit).await?)
    }

    pub async fn edges_page(
        &mut self,
        node: &GraphNode,
        request: EdgePageRequest,
    ) -> Result<EdgePage, ViewError> {
        Ok(self.inner.edges_page(node, request).await?)
    }

    pub async fn lod_summary(&mut self) -> Result<LodSummary, ViewError> {
        Ok(self.inner.lod_summary().await?)
    }

    pub async fn scope_freshness_matching_before(
        &mut self,
        now_ms: i64,
        limit: usize,
        query: &ScopeFreshnessQuery,
        before_ms: Option<i64>,
    ) -> Result<ScopeFreshnessReport, ViewError> {
        Ok(self
            .inner
            .scope_freshness_matching_before(now_ms, limit, query, before_ms)
            .await?)
    }

    pub async fn scope_freshness_matching(
        &mut self,
        now_ms: i64,
        limit: usize,
        query: &ScopeFreshnessQuery,
    ) -> Result<ScopeFreshnessReport, ViewError> {
        Ok(self
            .inner
            .scope_freshness_matching(now_ms, limit, query)
            .await?)
    }
}
