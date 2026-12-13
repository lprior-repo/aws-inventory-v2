use super::*;

pub(super) fn validate(
    store: &PgStore,
    works: &[WorkSpec],
    first: &WorkSpec,
) -> Result<(), StoreError> {
    for work in works {
        work.validate_context()?;
        if work.sweep() != first.sweep() || work.scope().account() != first.scope().account() {
            return Err(StoreError::Invalid(
                "batch work items must share one sweep and account",
            ));
        }
        if !store.registry.allows(work.scope()) {
            return Err(StoreError::Invalid(
                "work scope is not in immutable catalog",
            ));
        }
    }
    Ok(())
}

pub(super) async fn require_existing(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
) -> Result<(), StoreError> {
    let scopes = scope_keys(works)?;
    let missing: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM UNNEST($2::bytea[]) AS incoming(scope_key) \
         WHERE NOT EXISTS (SELECT 1 FROM inventory.work_queue w \
         WHERE w.sweep_id=$1 AND w.scope_key=incoming.scope_key))",
    )
    .bind(sweep.as_str())
    .bind(&scopes)
    .fetch_one(&mut **tx)
    .await?;
    if missing {
        return Err(StoreError::Invalid("completed sweep cannot admit new work"));
    }
    Ok(())
}

fn scope_keys(works: &[WorkSpec]) -> Result<Vec<Vec<u8>>, StoreError> {
    works
        .iter()
        .map(|work| encode_scope(work.scope()))
        .collect()
}

pub(in crate::inventory::postgres) async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    works: &[WorkSpec],
    observed_at: i64,
    inherit_completion: bool,
) -> Result<(), StoreError> {
    let scopes = scope_keys(works)?;
    let tokens: Vec<_> = works.iter().map(|work| work.token.as_deref()).collect();
    let bindings: Vec<_> = works.iter().map(|work| work.bindings.as_slice()).collect();
    let contexts: Vec<_> = works.iter().map(|work| work.context.as_slice()).collect();
    let unavailable: Vec<_> = works.iter().map(WorkSpec::is_region_unavailable).collect();
    let priorities: Vec<_> = works.iter().map(WorkSpec::early_start).collect();
    sqlx::query(
        "WITH inserted AS (
             INSERT INTO work_queue(sweep_id,scope_key,token,bindings,context,state,generation,lease_until,last_complete,early_start)
             SELECT $1,k,t,b,c,CASE WHEN unavailable THEN 2 ELSE 0 END,0,0,
                    COALESCE(history.observed,-1),priority AND history.observed IS NULL
             FROM UNNEST($2::bytea[],$3::bytea[],$4::bytea[],$5::bytea[],$6::bool[],$10::bool[])
                 WITH ORDINALITY AS u(k,t,b,c,unavailable,priority,ordinal)
             LEFT JOIN LATERAL (
                 SELECT MAX(observed_at) AS observed FROM scope_outcomes
                 WHERE $7 AND NOT unavailable AND scope_key=k AND outcome='complete'
             ) history ON true
             ORDER BY ordinal
             ON CONFLICT DO NOTHING RETURNING scope_key,state
         )
         INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
         SELECT $1,scope_key,'unobserved',$8,$9 FROM inserted WHERE state=2
         ON CONFLICT DO NOTHING",
    )
    .bind(sweep.as_str())
    .bind(&scopes)
    .bind(&tokens)
    .bind(&bindings)
    .bind(&contexts)
    .bind(&unavailable)
    .bind(inherit_completion)
    .bind(observed_at)
    .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
    .bind(&priorities)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
