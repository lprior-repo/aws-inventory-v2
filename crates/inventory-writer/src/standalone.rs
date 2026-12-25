//! Standalone sweeps use the same durable acknowledgements as fleet workers.
//! The underlying store still owns claims, lease authority and projection.
//! Fleet sweeps must use WriterHandle::fleet_store for coordinator fencing.
use crate::WriterHandle;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_engine::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, PendingProjection, PgStore,
    ProjectionAck, ProjectionIdentity, ProjectionState, ProjectionStore, SchemaRegistry,
    StoreError, SweepId, SweepSummary, WorkLease, WorkSpec,
};

impl InventoryStore for WriterHandle {
    async fn validate_catalog(&self, catalog: &[u8]) -> Result<(), StoreError> {
        self.store.validate_catalog(catalog).await
    }
    async fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), StoreError> {
        self.store.validate_runtime_catalog(catalog).await
    }
    async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        self.store.seed_works(works).await
    }
    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.store.claim(sweep, now_ms, lease_ms).await
    }
    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.store.claim_batch(sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.store
            .claim_batch_with_depth(sweep, now_ms, lease_ms, limit)
            .await
    }
    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.store.claim_with_depth(sweep, now_ms, lease_ms).await
    }
    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        WriterHandle::commit_page(self, page).await
    }
    async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        WriterHandle::commit_page_with_expected_children(self, page, expected_children, keep_ms)
            .await
    }
    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        WriterHandle::commit_page_keeping(self, page, lease_ms).await
    }
    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        WriterHandle::finish_scope(self, lease, outcome, observed_at_ms, detail).await
    }
    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        self.flush_scope(lease.scope()).await?;
        self.store.renew_lease(lease, lease_ms).await
    }
    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        self.flush_scope(lease.scope()).await?;
        self.store.release_lease(lease).await
    }
    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        self.store.discover_active_sweep().await
    }
    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        self.store.discover_active_sweep_for(account).await
    }
    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        self.store
            .create_sweep_manifest(sweep, account.as_str())
            .await
    }
    async fn create_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &inventory_engine::inventory::SweepPlan,
    ) -> Result<(), StoreError> {
        self.store
            .create_sweep_manifest_with_plan(sweep, account, plan)
            .await
    }
    async fn create_fleet_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        regions: Option<&[String]>,
        plan: &inventory_engine::inventory::SweepPlan,
    ) -> Result<(), StoreError> {
        self.store
            .create_fleet_sweep_manifest_with_plan(sweep, account, regions, plan)
            .await
    }

    async fn resume_sweep(&self, sweep: &SweepId, account: &AccountId) -> Result<(), StoreError> {
        self.store.resume_sweep(sweep, account).await
    }
    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        self.flush().await?;
        self.store.sweep_summary(sweep).await
    }
    fn registry(&self) -> &SchemaRegistry {
        self.store.registry()
    }
}

impl ProjectionStore for WriterHandle {
    type Snapshot = <PgStore as ProjectionStore>::Snapshot;
    type Delivery = <PgStore as ProjectionStore>::Delivery;

    async fn acquire_projection_delivery(&self) -> Result<Self::Delivery, StoreError> {
        self.store.acquire_projection_delivery().await
    }
    async fn read_projection_identity(&self) -> Result<Option<ProjectionIdentity>, StoreError> {
        self.store.read_projection_identity().await
    }
    async fn write_projection_identity(
        &self,
        identity: &ProjectionIdentity,
    ) -> Result<(), StoreError> {
        self.store.write_projection_identity(identity).await
    }
    async fn mark_projection_rebuild_required(&self) -> Result<(), StoreError> {
        self.store.mark_projection_rebuild_required().await
    }
    async fn request_graph_rebuild(&self) -> Result<(), StoreError> {
        self.store.request_graph_rebuild().await
    }
    async fn drain_projection(&self, limit: u16) -> Result<Vec<PendingProjection>, StoreError> {
        self.store.drain_projection(limit).await
    }
    async fn ack_projection(&self, ack: ProjectionAck) -> Result<u64, StoreError> {
        self.store.ack_projection(ack).await
    }
    async fn ack_projection_batch(&self, acks: &[ProjectionAck]) -> Result<u64, StoreError> {
        self.store.ack_projection_batch(acks).await
    }
    async fn ack_projection_rebuild(
        &self,
        revision: i64,
        identity: &ProjectionIdentity,
    ) -> Result<u64, StoreError> {
        self.store.ack_projection_rebuild(revision, identity).await
    }
    async fn begin_projection_snapshot(&self) -> Result<Self::Snapshot, StoreError> {
        self.store.begin_projection_snapshot().await
    }
    async fn projection_state(&self) -> Result<ProjectionState, StoreError> {
        self.store.projection_state().await
    }
}
