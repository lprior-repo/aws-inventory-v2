mod manifest;
pub(super) use manifest::load_full_sweep_plan_authority;
pub use manifest::load_work_scope_lineage;
pub use manifest::load_work_scope_lineages;
#[cfg(feature = "memory-shadow")]
pub(super) use manifest::record_memory_plan;
mod resume;
pub(super) mod seed;
pub(super) mod statistics;

use super::{PgStore, accounts, completion, fleet, lease};
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{StoreError, SweepId, WorkLease, WorkSpec};
use inventory_core::inventory::ScopeOutcome;
use sqlx::{Postgres, Transaction};

const ANALYZE_SEED_ROWS: usize = 1_000;
const SEED_CHUNK: usize = 5_000;

impl PgStore {
    pub async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        self.seed_works_guarded(works, None).await
    }

    pub(super) async fn seed_works_guarded(
        &self,
        works: &[WorkSpec],
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let Some(first) = works.first() else {
            return Ok(());
        };
        seed::validate(self, works, first)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, first.scope().account()).await?;
        let completed =
            accounts::seed_state(&mut tx, first.sweep(), first.scope().account(), false).await?;
        accounts::active(&mut tx, first.scope().account(), Some(first.sweep())).await?;
        let mode = if completed {
            seed::SeedMode::ExistingSeedRetry
        } else {
            seed::classify(&mut tx, first.scope().account()).await?
        };
        // Completion uses this same lease fence. Once published, a sweep's
        // work-set is immutable: allow existing-key retries, never new roots.
        if matches!(mode, seed::SeedMode::ExistingSeedRetry) {
            for batch in works.chunks(SEED_CHUNK) {
                seed::require_existing(&mut tx, first.sweep(), batch).await?;
            }
            tx.commit().await?;
            return Ok(());
        }
        // Validate that if retained history is terminal, we do not admit new roots
        for batch in works.chunks(SEED_CHUNK) {
            seed::validate_terminal_history(&mut tx, first.sweep(), batch).await?;
        }
        let observed_at = now()?;
        for batch in works.chunks(SEED_CHUNK) {
            seed::insert_mode(&mut tx, first.sweep(), batch, observed_at, mode).await?;
        }
        // Duplicate scopes keep their first spec. A later runnable duplicate
        // cannot make an excluded root pending; decide completion from the
        // persisted queue rather than from every input spec's availability.
        if works.iter().any(WorkSpec::is_region_unavailable) {
            completion::excluded_roots(
                &mut tx,
                first.sweep(),
                first.scope().account(),
                observed_at,
            )
            .await?;
        }
        tx.commit().await?;
        // Every claim runs under the global lease lock. A freshly seeded queue
        // has no statistics until autovacuum's next naptime (up to a minute),
        // and claims planned without them made the lock the sweep's bottleneck.
        // Seeding is already durable, so a failed statistics refresh only
        // costs claim speed and must not fail the sweep.
        if works.len() >= ANALYZE_SEED_ROWS
            && let Err(error) = self
                .statistics
                .refresh(async {
                    tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        sqlx::query("ANALYZE inventory.work_queue").execute(&self.pool),
                    )
                    .await
                    .map_err(|_| sqlx::Error::PoolTimedOut)?
                    .map(|_| ())
                })
                .await
        {
            tracing::warn!(%error, "could not refresh work queue statistics");
        }
        Ok(())
    }
}

pub(super) async fn finish(
    tx: &mut Transaction<'_, Postgres>,
    lease: &WorkLease,
    outcome: ScopeOutcome,
    at: i64,
    detail: Option<&str>,
) -> Result<(), StoreError> {
    let scope = encode_scope(lease.scope())?;
    sqlx::query("INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail) VALUES($1,$2,$3,$4,$5) ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,observed_at=EXCLUDED.observed_at,detail=EXCLUDED.detail")
        .bind(lease.sweep().as_str()).bind(&scope).bind(outcome.as_str()).bind(at).bind(detail)
        .execute(&mut **tx).await?;
    sqlx::query("UPDATE work_queue SET state=2,lease_until=0,last_complete=CASE WHEN $3 THEN $4 ELSE last_complete END WHERE sweep_id=$1 AND scope_key=$2")
        .bind(lease.sweep().as_str()).bind(&scope).bind(outcome == ScopeOutcome::Complete).bind(at)
        .execute(&mut **tx).await?;
    Ok(())
}

pub(super) fn now() -> Result<i64, StoreError> {
    let elapsed = std::time::UNIX_EPOCH
        .elapsed()
        .map_err(|_| StoreError::Invalid("system clock before epoch"))?;
    i64::try_from(elapsed.as_millis())
        .map_err(|_| StoreError::Invalid("timestamp exceeds i64 range"))
}

#[cfg(test)]
mod tests;
