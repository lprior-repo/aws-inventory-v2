use super::{PgStore, accounts, fleet};
use crate::inventory::work::transitions::{decode_scope, encode_scope};
use crate::inventory::{StoreError, SweepId, WorkLease};
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};

mod claim;
#[cfg(test)]
pub(in crate::inventory::postgres) use claim::STANDALONE_CLAIM;

const INDEXED_CLAIM_LIMIT: i64 = 256;

#[derive(Clone, Copy)]
pub(super) struct LeaseInterval {
    pub(super) now_ms: i64,
    pub(super) lease_ms: i64,
}

struct ClaimBatchOptions {
    limit: u16,
    with_depth: bool,
}

struct ClaimBatchRequest<'a> {
    interval: LeaseInterval,
    options: ClaimBatchOptions,
    guard: Option<&'a fleet::FleetLease>,
}
macro_rules! claim_query {
    ($filter:literal, $depth:literal) => {
        concat!(
            "WITH candidate AS MATERIALIZED (SELECT scope_key,generation,last_complete,early_start,md5(scope_key)::uuid AS claim_digest FROM work_queue WHERE sweep_id=$1 AND (state=0 OR (state=1 AND lease_until<=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint)) ORDER BY last_complete,early_start DESC,claim_digest,scope_key LIMIT $3 FOR UPDATE SKIP LOCKED), claimed AS MATERIALIZED (UPDATE work_queue w SET state=1,generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,authority_generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,lease_until=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint + $2,authority_complete=CASE WHEN w.token IS NULL OR w.authority_complete=1 THEN 1 ELSE 0 END FROM candidate c WHERE w.sweep_id=$1 AND w.scope_key=c.scope_key",
            $filter,
            " RETURNING w.scope_key,w.generation,w.token,w.bindings,w.context,w.lease_until,c.generation AS previous_generation,c.last_complete AS claim_last_complete,c.early_start AS claim_early_start,c.claim_digest) SELECT scope_key,generation,token,bindings,context,lease_until,previous_generation,claim_last_complete,claim_early_start,claim_digest", $depth, " FROM claimed ORDER BY claim_last_complete,claim_early_start DESC,claim_digest,scope_key"
        )
    };
}
macro_rules! fleet_claim {
    ($filter:literal, false) => { claim_query!($filter, "") };
    ($filter:literal, true) => {
        claim_query!($filter, ", (SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state IN(0,1)) AS pending_depth")
    };
}

pub(super) const CLAIM: &str = fleet_claim!(
    " AND w.scope_key=ANY(ARRAY(SELECT scope_key FROM candidate))",
    false
);
const CLAIM_BULK: &str = fleet_claim!("", false);
const CLAIM_WITH_DEPTH: &str = fleet_claim!(
    " AND w.scope_key=ANY(ARRAY(SELECT scope_key FROM candidate))",
    true
);
const CLAIM_BULK_WITH_DEPTH: &str = fleet_claim!("", true);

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
        self.claim_batch_guarded(sweep, LeaseInterval { now_ms, lease_ms }, limit, None)
            .await
    }
    pub async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_with_depth_guarded(sweep, LeaseInterval { now_ms, lease_ms }, limit, None)
            .await
    }

    pub(super) async fn claim_batch_guarded(
        &self,
        sweep: &SweepId,
        interval: LeaseInterval,
        limit: u16,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_inner(
            sweep,
            ClaimBatchRequest {
                interval,
                options: ClaimBatchOptions {
                    limit,
                    with_depth: false,
                },
                guard,
            },
        )
        .await
    }

    pub(super) async fn claim_batch_with_depth_guarded(
        &self,
        sweep: &SweepId,
        interval: LeaseInterval,
        limit: u16,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.claim_batch_inner(
            sweep,
            ClaimBatchRequest {
                interval,
                options: ClaimBatchOptions {
                    limit,
                    with_depth: true,
                },
                guard,
            },
        )
        .await
    }

    async fn claim_batch_inner(
        &self,
        sweep: &SweepId,
        request: ClaimBatchRequest<'_>,
    ) -> Result<Vec<WorkLease>, StoreError> {
        let ClaimBatchRequest {
            interval,
            options,
            guard,
        } = request;
        let LeaseInterval { now_ms, lease_ms } = interval;
        let ClaimBatchOptions { limit, with_depth } = options;
        if limit == 0 {
            return Err(StoreError::Invalid("claim batch limit is zero"));
        }
        validate_interval(now_ms, lease_ms)?;
        let mut tx = self.pool.begin().await?;
        let options = claim::ClaimRowOptions {
            lease_ms,
            limit: i64::from(limit),
            with_depth,
        };
        let (leases, pending_depth) = if let Some(present_guard) = guard {
            authorize_fleet(&mut tx, sweep, present_guard).await?;
            claim_rows(&mut tx, sweep, &options, present_guard).await?
        } else {
            claim::standalone_rows(&mut tx, sweep, &options).await?
        };
        tx.commit().await?;
        Ok(finish_claim_batch(leases, pending_depth))
    }

    pub async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.claim_with_depth_guarded(sweep, LeaseInterval { now_ms, lease_ms }, None)
            .await
    }

    pub(super) async fn claim_with_depth_guarded(
        &self,
        sweep: &SweepId,
        interval: LeaseInterval,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<Option<WorkLease>, StoreError> {
        let mut leases = self
            .claim_batch_inner(
                sweep,
                ClaimBatchRequest {
                    interval,
                    options: ClaimBatchOptions {
                        limit: 1,
                        with_depth: true,
                    },
                    guard,
                },
            )
            .await?;
        Ok(leases.pop())
    }
}

#[cfg(test)]
mod tests;

async fn authorize_fleet(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    guard: &fleet::FleetLease,
) -> Result<(), StoreError> {
    lock_shared(tx).await?;
    fleet::validate_shared(tx, guard).await?;
    accounts::validate(tx, sweep, guard.account(), false).await?;
    accounts::active(tx, guard.account(), Some(sweep)).await?;
    Ok(())
}

async fn claim_rows(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    options: &claim::ClaimRowOptions,
    guard: &fleet::FleetLease,
) -> Result<(Vec<WorkLease>, Option<u64>), StoreError> {
    let claim::ClaimRowOptions {
        lease_ms,
        limit,
        with_depth,
    } = *options;
    let statement = match (limit <= INDEXED_CLAIM_LIMIT, with_depth) {
        (true, false) => CLAIM,
        (false, false) => CLAIM_BULK,
        (true, true) => CLAIM_WITH_DEPTH,
        (false, true) => CLAIM_BULK_WITH_DEPTH,
    };
    let rows = sqlx::query(statement)
        .bind(sweep.as_str())
        .bind(lease_ms)
        .bind(limit)
        .fetch_all(&mut **tx)
        .await?;
    let depth = decode_depth(rows.first(), with_depth)?;
    let coordinator = Some(std::sync::Arc::new(guard.clone()));
    let mut leases = Vec::with_capacity(rows.len());
    for row in rows {
        leases.push(decode(row, sweep, coordinator.clone())?);
    }
    Ok((leases, depth))
}

fn decode_depth(row: Option<&PgRow>, enabled: bool) -> Result<Option<u64>, StoreError> {
    let Some(present_row) = row.filter(|_| enabled) else {
        return Ok(None);
    };
    let count: i64 = present_row.try_get("pending_depth")?;
    u64::try_from(count)
        .map(Some)
        .map_err(|_| StoreError::Invalid("negative queue depth"))
}

fn finish_claim_batch(mut leases: Vec<WorkLease>, pending_depth: Option<u64>) -> Vec<WorkLease> {
    if let (Some(depth), Some(first)) = (pending_depth, leases.first_mut()) {
        first.pending_work = Some(depth);
    }
    leases
}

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
        payload: crate::inventory::work::LeasePayload::shared(
            decode_scope(row.try_get("scope_key")?)?,
            row.try_get("bindings")?,
            row.try_get("context")?,
        ),
        generation: row.try_get("generation")?,
        token: row
            .try_get::<Option<&[u8]>, _>("token")?
            .map(std::sync::Arc::from),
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
