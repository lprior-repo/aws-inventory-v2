use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_engine::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, PgFleetStore, SchemaRegistry,
    StoreError, SweepId, SweepSummary, WorkLease, WorkSpec,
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
    async fn validate_catalog(&self, catalog: &[u8]) -> Result<(), StoreError> {
        self.inner.validate_catalog(catalog).await
    }
    async fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), StoreError> {
        self.inner.validate_runtime_catalog(catalog).await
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
    async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.inner
            .claim_batch_with_depth(sweep, now_ms, lease_ms, limit)
            .await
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
    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        self.require_account(lease.scope().account())?;
        self.writer.flush_account(&self.account).await?;
        self.inner.renew_lease(lease, lease_ms).await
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

    fn registry(&self) -> &SchemaRegistry {
        self.inner.registry()
    }
}
