use super::{Input, Item};
use crate::inventory::StoreError;
use sqlx::{Postgres, Transaction};

// Preserve the established page-only statement and its four input arrays.
// Complete finishes also have a complete outcome, but retain different cursor
// and scheduling semantics; only the Item::Page variant can enter this path.
const ADVANCE: &str = "WITH input AS MATERIALIZED (\
    SELECT * FROM UNNEST($1::text[],$2::bytea[],$3::bigint[],$4::bigint[]) \
    i(sweep,scope,generation,observed_at)), outcome AS (\
    INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
    SELECT sweep,scope,'complete',observed_at FROM input \
    ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,\
    observed_at=EXCLUDED.observed_at,detail=NULL), updated AS (\
    UPDATE work_queue w SET state=2,token=NULL,lease_until=0 FROM input i \
    WHERE w.sweep_id=i.sweep AND w.scope_key=i.scope AND w.generation=i.generation \
    RETURNING 1) SELECT count(*) FROM updated";

pub(super) async fn advance_one(
    tx: &mut Transaction<'_, Postgres>,
    input: &Input<'_>,
) -> Result<(), StoreError> {
    let lease = input.item.lease();
    let updated = sqlx::query(
        "WITH outcome AS (INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         VALUES ($1,$2,'complete',$4) ON CONFLICT(sweep_id,scope_key) DO UPDATE \
         SET outcome='complete',observed_at=EXCLUDED.observed_at,detail=NULL) \
         UPDATE work_queue SET state=2,token=NULL,lease_until=0 \
         WHERE sweep_id=$1 AND scope_key=$2 AND generation=$3",
    )
    .bind(lease.sweep().as_str())
    .bind(input.scope.as_slice())
    .bind(lease.generation())
    .bind(input.item.observed_at())
    .execute(&mut **tx)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}

pub(super) async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[Input<'_>],
) -> Result<(), StoreError> {
    let mut sweeps = Vec::with_capacity(inputs.len());
    let mut scopes = Vec::with_capacity(inputs.len());
    let mut generations = Vec::with_capacity(inputs.len());
    let mut observed = Vec::with_capacity(inputs.len());
    for input in inputs {
        let Item::Page(item, _) = input.item else {
            return Err(StoreError::Invalid(
                "page-only terminal advance contains a finish",
            ));
        };
        sweeps.push(item.page.lease.sweep().as_str());
        scopes.push(input.scope.as_slice());
        generations.push(item.page.lease.generation());
        observed.push(item.page.observed_at_ms);
    }
    let count: i64 = sqlx::query_scalar(ADVANCE)
        .bind(sweeps)
        .bind(scopes)
        .bind(generations)
        .bind(observed)
        .fetch_one(&mut **tx)
        .await?;
    if usize::try_from(count).ok() != Some(inputs.len()) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}
