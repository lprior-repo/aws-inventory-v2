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
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, &account).await?;
        let inserted = sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES($1,$2,$3) ON CONFLICT(sweep_id) DO NOTHING")
            .bind(sweep.as_str()).bind(account.as_str()).bind(now()?)
            .execute(&mut *tx).await?;
        if awaiting && inserted.rows_affected() == 1 {
            sqlx::query("SELECT pg_notify($1, '')")
                .bind(channel(sweep)?)
                .execute(&mut *tx)
                .await?;
        }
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

// A channel is a hint only. Never copy identifiers into a notification or
// accept a notification as proof of ownership.
fn channel(sweep: &SweepId) -> Result<String, StoreError> {
    use sha2::{Digest, Sha224};
    base16ct::lower::encode_str(&Sha224::digest(sweep.as_str()), &mut [0; 56])
        .map(|hex| format!("inv_{hex}"))
        .map_err(|_| StoreError::Invalid("manifest channel encoding failed"))
}

impl PgStore {
    /// Wait for a deferred manifest. LISTEN before the snapshot closes the
    /// subscription race. Call once per idle cadence and race the wait with
    /// shutdown and the cadence timer. A single-slot pool only checks the
    /// snapshot, so manifest publication cannot be blocked by its own listener.
    pub async fn wait_for_manifest(
        &self,
        deferred: &[(SweepId, AccountId)],
    ) -> Result<Option<usize>, StoreError> {
        if deferred.is_empty() || deferred.len() > crate::cadence::MAX_PROFILES {
            return Err(StoreError::Invalid("invalid deferred profile count"));
        }
        let mut listener = sqlx::postgres::PgListener::connect_with(&self.pool).await?;
        let channels = deferred
            .iter()
            .map(|(sweep, _)| channel(sweep))
            .collect::<Result<Vec<_>, _>>()?;
        listener
            .listen_all(channels.iter().map(String::as_str))
            .await?;
        let ids: Vec<_> = deferred.iter().map(|(sweep, _)| sweep.as_str()).collect();
        let owners: Vec<_> = deferred.iter().map(|(_, owner)| owner.as_str()).collect();
        let ready = async |listener: &mut sqlx::postgres::PgListener| {
            sqlx::query_scalar::<_, i64>(
                "SELECT p.ordinality - 1 FROM UNNEST($1::text[], $2::text[]) \
                 WITH ORDINALITY AS p(sweep_id, account, ordinality) \
                 JOIN inventory.sweeps s USING(sweep_id, account) ORDER BY p.ordinality LIMIT 1",
            )
            .bind(&ids)
            .bind(&owners)
            .fetch_optional(listener)
            .await
        };
        let mut index = ready(&mut listener).await?;
        if index.is_none() && self.config.max_connections() > 1 {
            // Also recheck after a lost connection. No polling or unbounded
            // replay on spurious notifications; the regular timer is fallback.
            let _notification = listener.try_recv().await?;
            index = ready(&mut listener).await?;
        }
        index
            .map(|index| {
                usize::try_from(index)
                    .map_err(|_| StoreError::Invalid("invalid deferred profile index"))
            })
            .transpose()
    }
}
