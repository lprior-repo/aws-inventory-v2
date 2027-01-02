use crate::inventory::{StoreError, SweepId, WorkSpec};
use sqlx::{Postgres, Transaction};

const END: &str = "WITH pending AS (SELECT EXISTS(
    SELECT 1 FROM work_queue WHERE sweep_id=$1 AND state<>2) AS has)
UPDATE sweeps SET ended_at=CASE WHEN pending.has THEN 0
ELSE coalesce((SELECT max(o.observed_at) FROM scope_outcomes o JOIN work_queue w
    ON w.sweep_id=o.sweep_id AND w.scope_key=o.scope_key WHERE o.sweep_id=$1),$2::bigint) END
FROM pending WHERE sweeps.sweep_id=$1 AND sweeps.completed=0 AND (pending.has OR sweeps.ended_at=0)";

const MARK: &str = "WITH updated AS (UPDATE sweeps SET completed=1,ended_at=coalesce((
    SELECT max(o.observed_at) FROM scope_outcomes o JOIN work_queue w
    ON w.sweep_id=o.sweep_id AND w.scope_key=o.scope_key WHERE o.sweep_id=$1
),$2::bigint) WHERE sweep_id=$1 AND completed=0 AND NOT EXISTS(
    SELECT 1 FROM work_queue work LEFT JOIN scope_outcomes outcomes
    ON outcomes.sweep_id=work.sweep_id AND outcomes.scope_key=work.scope_key
    WHERE work.sweep_id=$1 AND work.generation>0
    AND (work.authority_generation<>work.generation OR outcomes.outcome IS DISTINCT FROM 'complete'
    AND (outcomes.outcome IS DISTINCT FROM 'unobserved' OR outcomes.detail IS DISTINCT FROM $3))
) RETURNING completed) SELECT coalesce((SELECT completed=1 FROM updated),EXISTS(
    SELECT 1 FROM sweeps WHERE sweep_id=$1 AND completed=1))";

pub(super) async fn record(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    at: i64,
) -> Result<bool, StoreError> {
    sqlx::query(END)
        .bind(sweep.as_str())
        .bind(at)
        .execute(&mut **tx)
        .await?;
    Ok(sqlx::query_scalar(MARK)
        .bind(sweep.as_str())
        .bind(at)
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .fetch_one(&mut **tx)
        .await?)
}
