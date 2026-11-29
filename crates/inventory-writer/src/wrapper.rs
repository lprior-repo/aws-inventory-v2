use inventory_core::inventory::{AccountId, ResourceKey, ScopeOutcome};
use inventory_engine::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, PendingProjection, PgFleetStore,
    ProjectionAck, ProjectionEdgeCursor, ProjectionEdgePage, ProjectionIdentity,
    ProjectionResource, ProjectionState, SchemaRegistry, StoreError, SweepId, SweepSummary,
    WorkLease, WorkSpec,
    postgres::{PgDelivery, PgProjectionSnapshot},
};

use crate::WriterHandle;

pub struct BufferedFleetStore<'a> {
    pub(crate) inner: PgFleetStore<'a>,
    pub(crate) writer: &'a WriterHandle,
    pub(crate) account: AccountId,
}

impl BufferedFleetStore<'_> {
    fn require_account(&self, account: &AccountId) -> Result<(), StoreError> {
        if account != &self.account {
            return Err(StoreError::AccountMismatch(
                account.clone(),
                Some(self.account.clone()),
            ));
        }
        Ok(())
    }
}

impl InventoryStore for BufferedFleetStore<'_> {
    type Snapshot = PgProjectionSnapshot;
    type Delivery = PgDelivery;

    async fn acquire_projection_delivery(&self) -> Result<Self::Delivery, StoreError> {
        self.inner.acquire_projection_delivery().await
    }
    async fn read_projection_identity(&self) -> Result<Option<ProjectionIdentity>, StoreError> {
        self.inner.read_projection_identity().await
    }
    async fn write_projection_identity(
        &self,
        identity: &ProjectionIdentity,
    ) -> Result<(), StoreError> {
        self.inner.write_projection_identity(identity).await
    }
    async fn mark_projection_rebuild_required(&self) -> Result<(), StoreError> {
        self.inner.mark_projection_rebuild_required().await
    }
    async fn request_graph_rebuild(&self) -> Result<(), StoreError> {
        self.inner.request_graph_rebuild().await
    }
    async fn validate_catalog(&self, catalog: &[u8]) -> Result<(), StoreError> {
        self.inner.validate_catalog(catalog).await
    }
    async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        self.inner.seed_works(works).await
    }
    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.inner.claim(sweep, now_ms, lease_ms).await
    }
    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.inner.claim_batch(sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.inner.claim_with_depth(sweep, now_ms, lease_ms).await
    }
    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        self.require_account(page.lease.scope().account())?;
        self.writer.commit_page(page).await
    }
    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.require_account(page.lease.scope().account())?;
        self.writer.commit_page_keeping(page, lease_ms).await
    }
    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        self.require_account(lease.scope().account())?;
        self.writer
            .finish_scope(lease, outcome, observed_at_ms, detail)
            .await
    }
    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        self.require_account(lease.scope().account())?;
        self.writer.flush_account(&self.account).await?;
        self.inner.release_lease(lease).await
    }
    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        self.inner.discover_active_sweep().await
    }
    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        self.inner.discover_active_sweep_for(account).await
    }
    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        self.inner.create_sweep_manifest(sweep, account).await
    }
    async fn resume_sweep(&self, sweep: &SweepId, account: &AccountId) -> Result<(), StoreError> {
        self.inner.resume_sweep(sweep, account).await
    }
    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        self.writer.flush_account(&self.account).await?;
        self.inner.sweep_summary(sweep).await
    }
    async fn drain_projection(&self, limit: u16) -> Result<Vec<PendingProjection>, StoreError> {
        self.inner.drain_projection(limit).await
    }
    async fn ack_projection(&self, ack: ProjectionAck) -> Result<u64, StoreError> {
        self.inner.ack_projection(ack).await
    }
    async fn begin_projection_snapshot(&self) -> Result<Self::Snapshot, StoreError> {
        self.inner.begin_projection_snapshot().await
    }
    async fn projection_state(&self) -> Result<ProjectionState, StoreError> {
        self.inner.projection_state().await
    }
    async fn projection_resources(
        &self,
        after: Option<ResourceKey>,
        limit: u16,
    ) -> Result<Vec<ProjectionResource>, StoreError> {
        self.inner.projection_resources(after, limit).await
    }
    async fn projection_resource(
        &self,
        key: &ResourceKey,
    ) -> Result<Option<ProjectionResource>, StoreError> {
        self.inner.projection_resource(key).await
    }
    async fn projection_edges(
        &self,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> Result<ProjectionEdgePage, StoreError> {
        self.inner.projection_edges(after, limit).await
    }
    async fn projection_edges_for(
        &self,
        key: &ResourceKey,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> Result<ProjectionEdgePage, StoreError> {
        self.inner.projection_edges_for(key, after, limit).await
    }
    fn registry(&self) -> &SchemaRegistry {
        self.inner.registry()
    }
}
