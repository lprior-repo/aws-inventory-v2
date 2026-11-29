use super::*;
use inventory_core::inventory::AccountId;

impl PgStore {
    /// Publish an immutable account identity for a sweep. Repeating the same
    /// identity is harmless; reusing a sweep id for another account is rejected.
    pub async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &str,
    ) -> Result<(), StoreError> {
        self.create_sweep_manifest_guarded(sweep, account, None)
            .await
    }

    pub(in crate::inventory::postgres) async fn create_sweep_manifest_guarded(
        &self,
        sweep: &SweepId,
        account: &str,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let account = AccountId::parse(account)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, &account).await?;
        accounts::validate(&mut tx, sweep, &account, false).await?;
        sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES($1,$2,$3) ON CONFLICT(sweep_id) DO NOTHING")
            .bind(sweep.as_str()).bind(account.as_str()).bind(now()?)
            .execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn sweep_manifest_account(
        &self,
        sweep: &SweepId,
    ) -> Result<Option<String>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT account FROM sweeps WHERE sweep_id=$1")
                .bind(sweep.as_str())
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Compatibility discovery for callers expecting one database-wide sweep.
    /// Returns `MultipleActiveSweeps` when independent accounts are collecting.
    /// Account-aware callers should use [`Self::discover_active_sweep_for`].
    pub async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let active = lease::active(&mut tx, None).await?;
        tx.commit().await?;
        Ok(active)
    }

    /// Discover this account's unfinished traversal, including legacy queued
    /// work without a manifest. Resume still requires a matching manifest.
    pub async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let active = accounts::active(&mut tx, account, None).await?;
        tx.commit().await?;
        Ok(active)
    }
}
