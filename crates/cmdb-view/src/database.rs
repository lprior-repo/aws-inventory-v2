pub mod native;
mod postgres;
mod types;

use crate::graph::GraphNode;
use crate::ViewError;
pub use types::{
    DatabaseCounts, EdgeCursor, EdgePage, EdgePageRequest, LodSummary, MAX_PAGE_LIMIT, PageCursor,
    PageRequest, ResourceFilter, ResourcePage, ResourceRow, ResourceRowPage, ResourceTag,
    ScopeFreshness, ScopeFreshnessReport, ScopeOutcomeCounts, StoredResource,
    StoredTagObservation, TagFilter, is_postgres_url,
};

pub struct Database {
    inner: postgres::Database,
}

pub struct DatabaseSnapshot {
    inner: postgres::Snapshot,
}

impl Database {
    pub async fn open(target: &str) -> Result<Self, ViewError> {
        let inner = postgres::Database::open(target).await?;
        Ok(Self { inner })
    }

    pub async fn snapshot(&self) -> Result<DatabaseSnapshot, ViewError> {
        let inner = self.inner.snapshot().await?;
        Ok(DatabaseSnapshot { inner })
    }

    pub async fn counts(&self) -> Result<DatabaseCounts, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.counts().await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn page(
        &self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourcePage, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.page(filter, request).await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn page_rows(
        &self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowPage, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.page_rows(filter, request).await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn detail(&self, node: &GraphNode) -> Result<Option<StoredResource>, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.detail(node).await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn edges_page(
        &self,
        node: &GraphNode,
        request: EdgePageRequest,
    ) -> Result<EdgePage, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.edges_page(node, request).await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn lod_summary(&self) -> Result<LodSummary, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.lod_summary().await?;
        snapshot.finish().await?;
        Ok(result)
    }

    pub async fn scope_freshness(
        &self,
        now_ms: i64,
        limit: usize,
    ) -> Result<ScopeFreshnessReport, ViewError> {
        let mut snapshot = self.snapshot().await?;
        let result = snapshot.inner.scope_freshness(now_ms, limit).await?;
        snapshot.finish().await?;
        Ok(result)
    }
}

impl DatabaseSnapshot {
    pub async fn finish(self) -> Result<(), ViewError> {
        self.inner.finish().await
    }

    pub async fn counts(&mut self) -> Result<DatabaseCounts, ViewError> {
        self.inner.counts().await
    }

    pub async fn page(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourcePage, ViewError> {
        self.inner.page(filter, request).await
    }

    pub async fn page_rows(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowPage, ViewError> {
        self.inner.page_rows(filter, request).await
    }

    pub async fn detail(&mut self, node: &GraphNode) -> Result<Option<StoredResource>, ViewError> {
        self.inner.detail(node).await
    }

    pub async fn edges_page(
        &mut self,
        node: &GraphNode,
        request: EdgePageRequest,
    ) -> Result<EdgePage, ViewError> {
        self.inner.edges_page(node, request).await
    }

    pub async fn lod_summary(&mut self) -> Result<LodSummary, ViewError> {
        self.inner.lod_summary().await
    }

    pub async fn scope_freshness(
        &mut self,
        now_ms: i64,
        limit: usize,
    ) -> Result<ScopeFreshnessReport, ViewError> {
        self.inner.scope_freshness(now_ms, limit).await
    }
}