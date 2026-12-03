use super::FleetLease;
use crate::inventory::postgres::PgStore;
use crate::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, SchemaRegistry, StoreError, SweepId,
    SweepSummary, WorkLease, WorkSpec,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};

/// An account coordinator capability over an existing PostgreSQL pool.
///
/// Admission, resume, and claims atomically check the live coordinator fence.
/// Pages already in flight retain their independent work-lease fences, allowing
/// cancellation to drain a valid page without losing its durable checkpoint.
#[derive(Clone)]
pub struct PgFleetStore<'a> {
    pub(super) store: &'a PgStore,
    pub(super) lease: FleetLease,
}

impl InventoryStore for PgFleetStore<'_> {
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
        self.store
            .seed_works_guarded(works, Some(&self.lease))
            .await
    }

    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        let leases = self
            .store
            .claim_batch_guarded(sweep, now_ms, lease_ms, 1, Some(&self.lease))
            .await?;
        Ok(leases.into_iter().next())
    }

    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.store
            .claim_batch_guarded(sweep, now_ms, lease_ms, limit, Some(&self.lease))
            .await
    }
    async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.store
            .claim_batch_with_depth_guarded(sweep, now_ms, lease_ms, limit, Some(&self.lease))
            .await
    }

    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.store
            .claim_with_depth_guarded(sweep, now_ms, lease_ms, Some(&self.lease))
            .await
    }

    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        self.store.commit_page(page).await
    }

    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.store.commit_page_keeping(page, lease_ms).await
    }

    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        self.store
            .finish_scope(lease, outcome, observed_at_ms, detail)
            .await
    }

    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        self.store.renew_lease(lease, lease_ms).await
    }
    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        self.store.release_lease(lease).await
    }

    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        self.store
            .discover_active_sweep_for(self.lease.account())
            .await
    }

    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        super::same_account(&self.lease, account)?;
        self.store.discover_active_sweep_for(account).await
    }

    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        self.store
            .create_sweep_manifest_guarded(sweep, account.as_str(), Some(&self.lease))
            .await
    }

    async fn resume_sweep(&self, sweep: &SweepId, account: &AccountId) -> Result<(), StoreError> {
        self.store
            .resume_sweep_guarded(sweep, account, Some(&self.lease))
            .await
    }

    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        self.store.sweep_summary(sweep).await
    }

    fn registry(&self) -> &SchemaRegistry {
        self.store.registry()
    }
}
