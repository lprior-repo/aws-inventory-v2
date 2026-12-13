use super::{PgStore, accounts, fleet};
use crate::inventory::work::transitions::{decode_scope, encode_scope};
use crate::inventory::{StoreError, SweepId, WorkLease};
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};

// The materialized candidate already bounds eligibility and owns the row locks.
// An explicit primary-key lookup keeps PostgreSQL from scanning the whole
// queue when it plans a small parameterized claim as a hash join. Larger
// batches retain the existing plan because they can touch many queue pages.
const INDEXED_CLAIM_LIMIT: i64 = 256;
// The same server statement clock controls eligibility and the new deadline.
// Row locks use SKIP LOCKED, so this snapshot cannot go stale waiting for a claimant.
macro_rules! claim_query {
    ($filter:literal) => {
        concat!(
            "WITH candidate AS (SELECT scope_key,generation FROM work_queue WHERE sweep_id=$1 AND (state=0 OR (state=1 AND lease_until<=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint)) ORDER BY last_complete,early_start DESC,md5(scope_key)::uuid,scope_key LIMIT $3 FOR UPDATE SKIP LOCKED) UPDATE work_queue w SET state=1,generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,authority_generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,lease_until=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint + $2,authority_complete=CASE WHEN w.token IS NULL OR w.authority_complete=1 THEN 1 ELSE 0 END FROM candidate c WHERE w.sweep_id=$1 AND w.scope_key=c.scope_key",
            $filter,
            " RETURNING w.scope_key,w.generation,w.token,w.bindings,w.context,w.lease_until,c.generation AS previous_generation"
        )
    };
}
pub(super) const CLAIM: &str =
    claim_query!(" AND w.scope_key=ANY(ARRAY(SELECT scope_key FROM candidate))");
const CLAIM_BULK: &str = claim_query!("");

impl PgStore {
    pub async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        let batch = self.claim_batch(sweep, now_ms, lease_ms, 1).await?;
        Ok(batch.into_iter().next())
    }

    pub async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_guarded(sweep, now_ms, lease_ms, limit, None)
            .await
    }
    pub async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_with_depth_guarded(sweep, now_ms, lease_ms, limit, None)
            .await
    }

    pub(super) async fn claim_batch_guarded(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_inner(sweep, now_ms, lease_ms, limit, guard, false)
            .await
    }

    pub(super) async fn claim_batch_with_depth_guarded(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_inner(sweep, now_ms, lease_ms, limit, guard, true)
            .await
    }

    async fn claim_batch_inner(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
        guard: Option<&fleet::FleetLease>,
        with_depth: bool,
    ) -> Result<Vec<WorkLease>, StoreError> {
        if limit == 0 {
            return Err(StoreError::Invalid("claim batch limit is zero"));
        }
        validate_interval(now_ms, lease_ms)?;
        let mut tx = self.pool.begin().await?;
        authorize(&mut tx, sweep, guard).await?;
        let mut leases = claim_rows(&mut tx, sweep, lease_ms, i64::from(limit), guard).await?;
        let pending_work = if with_depth {
            populate_depth(&mut tx, sweep, !leases.is_empty()).await?
        } else {
            None
        };
        tx.commit().await?;
        leases.sort_unstable_by(|left, right| left.scope().cmp(right.scope()));
        if let (Some(pending_work), Some(first)) = (pending_work, leases.first_mut()) {
            first.pending_work = Some(pending_work);
        }
        Ok(leases)
    }

    pub async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.claim_with_depth_guarded(sweep, now_ms, lease_ms, None)
            .await
    }

    pub(super) async fn claim_with_depth_guarded(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Option<WorkLease>, StoreError> {
        validate_interval(now_ms, lease_ms)?;
        let mut tx = self.pool.begin().await?;
        authorize(&mut tx, sweep, guard).await?;
        let rows = claim_rows(&mut tx, sweep, lease_ms, 1, guard).await?;
        let mut lease = rows.into_iter().next();
        let pending_work = populate_depth(&mut tx, sweep, lease.is_some()).await?;
        tx.commit().await?;
        if let (Some(pending_work), Some(lease)) = (pending_work, lease.as_mut()) {
            lease.pending_work = Some(pending_work);
        }
        Ok(lease)
    }
}

#[cfg(test)]
mod tests;

async fn authorize(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    guard: Option<&fleet::FleetLease>,
) -> Result<(), StoreError> {
    if let Some(guard) = guard {
        lock_shared(tx).await?;
        fleet::validate_shared(tx, guard).await?;
        accounts::validate(tx, sweep, guard.account(), false).await?;
        accounts::active(tx, guard.account(), Some(sweep)).await?;
    } else {
        accounts::active_for_sweep(tx, sweep).await?;
    }
    Ok(())
}

async fn claim_rows(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    lease_ms: i64,
    limit: i64,
    guard: Option<&fleet::FleetLease>,
) -> Result<Vec<WorkLease>, StoreError> {
    let statement = if limit <= INDEXED_CLAIM_LIMIT {
        CLAIM
    } else {
        CLAIM_BULK
    };
    let rows = sqlx::query(statement)
        .bind(sweep.as_str())
        .bind(lease_ms)
        .bind(limit)
        .fetch_all(&mut **tx)
        .await?;
    let coordinator = guard.cloned().map(std::sync::Arc::new);
    let mut leases = Vec::with_capacity(rows.len());
    for row in rows {
        leases.push(decode(row, sweep, coordinator.clone())?);
    }
    Ok(leases)
}

async fn populate_depth(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    has_lease: bool,
) -> Result<Option<u64>, StoreError> {
    if !has_lease {
        return Ok(None);
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND state IN(0,1)")
            .bind(sweep.as_str())
            .fetch_one(&mut **tx)
            .await?;
    Ok(Some(u64::try_from(count).map_err(|_| {
        StoreError::Invalid("negative queue depth")
    })?))
}

// Keep validation of the legacy clock argument without using it for eligibility.
fn validate_interval(now: i64, duration: i64) -> Result<(), StoreError> {
    if now < 0 || duration < 1 {
        return Err(StoreError::Invalid("invalid lease interval"));
    }
    now.checked_add(duration)
        .map(|_| ())
        .ok_or(StoreError::Invalid("lease interval overflow"))
}

fn decode(
    row: PgRow,
    sweep: &SweepId,
    coordinator: Option<std::sync::Arc<fleet::FleetLease>>,
) -> Result<WorkLease, StoreError> {
    row.try_get::<i64, _>("previous_generation")?
        .checked_add(1)
        .ok_or(StoreError::LeaseGenerationOverflow)?;
    Ok(WorkLease {
        sweep: sweep.clone(),
        scope: decode_scope(&row.try_get::<Vec<u8>, _>("scope_key")?)?,
        generation: row.try_get("generation")?,
        token: row.try_get("token")?,
        bindings: row.try_get("bindings")?,
        context: row.try_get("context")?,
        lease_until_ms: row.try_get("lease_until")?,
        pending_work: None,
        coordinator,
    })
}

pub(super) async fn lock(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock(14)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn lock_shared(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared(14)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn settle(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock(14,4)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn active(
    tx: &mut Transaction<'_, Postgres>,
    expected: Option<&SweepId>,
) -> Result<Option<SweepId>, StoreError> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT sweep_id FROM work_queue WHERE state IN(0,1) ORDER BY sweep_id LIMIT 2",
    )
    .fetch_all(&mut **tx)
    .await?;
    accounts::unique_active_sweep(rows, expected)
}

pub(super) async fn validate(
    tx: &mut Transaction<'_, Postgres>,
    lease: &WorkLease,
    now: i64,
) -> Result<(), StoreError> {
    let valid: Option<bool> = sqlx::query_scalar("SELECT state IN(1,2) AND generation=$3 AND authority_generation=generation AND lease_until>$4 AND token IS NOT DISTINCT FROM $5 FROM work_queue WHERE sweep_id=$1 AND scope_key=$2 FOR UPDATE")
        .bind(lease.sweep().as_str())
        .bind(encode_scope(lease.scope())?)
        .bind(lease.generation())
        .bind(now)
        .bind(lease.token())
        .fetch_optional(&mut **tx)
        .await?;
    if valid != Some(true) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}

pub(super) async fn references(
    tx: &mut Transaction<'_, Postgres>,
    reviewed: bool,
) -> Result<(), StoreError> {
    if reviewed {
        sqlx::query("SELECT pg_advisory_xact_lock(14,2)")
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}
