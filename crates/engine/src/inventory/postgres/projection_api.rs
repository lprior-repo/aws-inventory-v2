use super::{
    PgDelivery, PgProjectionSnapshot, PgStore, outbox, projection_delivery, projection_read,
    projection_state,
};
use crate::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, PendingProjection, ProjectionAck,
    ProjectionIdentity, ProjectionState, ProjectionStore, SchemaRegistry, StoreError, SweepId,
    SweepSummary, WorkLease, WorkSpec,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};

impl ProjectionStore for PgStore {
    type Snapshot = PgProjectionSnapshot;
    type Delivery = PgDelivery;

    async fn acquire_projection_delivery(&self) -> Result<Self::Delivery, StoreError> {
        projection_delivery::acquire(self).await
    }
    async fn read_projection_identity(&self) -> Result<Option<ProjectionIdentity>, StoreError> {
        projection_state::identity(self).await
    }
    async fn write_projection_identity(
        &self,
        identity: &ProjectionIdentity,
    ) -> Result<(), StoreError> {
        projection_state::write_identity(self, identity).await
    }
    async fn mark_projection_rebuild_required(&self) -> Result<(), StoreError> {
        projection_state::mark_rebuild(self).await
    }
    async fn request_graph_rebuild(&self) -> Result<(), StoreError> {
        outbox::request_rebuild(self).await
    }
    async fn drain_projection(&self, limit: u16) -> Result<Vec<PendingProjection>, StoreError> {
        outbox::drain(self, limit).await
    }
    async fn isolated_resources(
        &self,
        keys: &[&inventory_core::inventory::ResourceKey],
    ) -> Result<Vec<crate::inventory::ProjectionResource>, StoreError> {
        projection_read::isolated(self, keys).await
    }
    async fn ack_projection(&self, ack: ProjectionAck) -> Result<u64, StoreError> {
        outbox::ack(self, ack, None).await
    }
    async fn ack_projection_batch(&self, acks: &[ProjectionAck]) -> Result<u64, StoreError> {
        outbox::ack_batch(self, acks).await
    }
    async fn ack_projection_rebuild(
        &self,
        revision: i64,
        identity: &ProjectionIdentity,
    ) -> Result<u64, StoreError> {
        outbox::ack(self, ProjectionAck::full_rebuild(revision)?, Some(identity)).await
    }
    async fn begin_projection_snapshot(&self) -> Result<Self::Snapshot, StoreError> {
        projection_read::begin(self).await
    }
    async fn projection_state(&self) -> Result<ProjectionState, StoreError> {
        projection_state::state(self).await
    }
}

impl InventoryStore for PgStore {
    async fn validate_catalog(&self, catalog: &[u8]) -> Result<(), StoreError> {
        PgStore::validate_catalog(self, catalog).await
    }
    async fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), StoreError> {
        PgStore::validate_runtime_catalog(self, catalog).await
    }
    async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        PgStore::seed_works(self, works).await
    }
    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        PgStore::claim(self, sweep, now_ms, lease_ms).await
    }
    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        PgStore::claim_batch(self, sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        PgStore::claim_batch_with_depth(self, sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        PgStore::claim_with_depth(self, sweep, now_ms, lease_ms).await
    }
    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        PgStore::commit_page(self, page).await
    }
    async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        PgStore::commit_page_with_expected_children(self, page, expected_children, keep_ms).await
    }
    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        PgStore::commit_page_keeping(self, page, lease_ms).await
    }
    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        PgStore::finish_scope(self, lease, outcome, observed_at_ms, detail).await
    }
    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        PgStore::renew_lease(self, lease, lease_ms).await
    }
    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        PgStore::release_lease(self, lease).await
    }
    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        PgStore::discover_active_sweep(self).await
    }
    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        PgStore::discover_active_sweep_for(self, account).await
    }
    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        PgStore::create_sweep_manifest(self, sweep, account.as_str()).await
    }
    async fn create_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &crate::inventory::SweepPlan,
    ) -> Result<(), StoreError> {
        PgStore::create_sweep_manifest_with_plan(self, sweep, account, plan).await
    }
    async fn create_fleet_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        regions: Option<&[String]>,
        plan: &crate::inventory::SweepPlan,
    ) -> Result<(), StoreError> {
        PgStore::create_fleet_sweep_manifest_with_plan(self, sweep, account, regions, plan).await
    }
    async fn resume_sweep(&self, sweep: &SweepId, account: &AccountId) -> Result<(), StoreError> {
        PgStore::resume_sweep(self, sweep, account).await
    }
    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        PgStore::sweep_summary(self, sweep).await
    }
    fn registry(&self) -> &SchemaRegistry {
        &self.registry
    }
}
