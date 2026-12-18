//! The batch validator already locked distinct (sweep, scope) rows. Every
//! effect below is local to one such row. A collision with an earlier token
//! ends just that scope and suppresses its retained lease.
use super::super::batching::{Input, Item, Outcome};
use crate::inventory::{StoreError, work::kept_until};
use sqlx::{Postgres, Transaction};

const ADVANCE: &str = "
WITH input AS MATERIALIZED (
    SELECT * FROM UNNEST($1::text[], $2::bytea[], $3::bigint[], $4::bigint[],
        $5::bytea[], $6::bytea[], $7::bigint[])
        WITH ORDINALITY i(sweep,scope,generation,observed_at,digest,token,deadline,ordinal)
), inserted AS (
    INSERT INTO work_tokens(sweep_id,scope_key,digest)
    SELECT sweep,scope,digest FROM input WHERE digest IS NOT NULL
    ON CONFLICT DO NOTHING RETURNING sweep_id,scope_key
), decisions AS MATERIALIZED (
    SELECT i.*, i.digest IS NOT NULL AND t.scope_key IS NULL AS repeated
    FROM input i LEFT JOIN inserted t ON (t.sweep_id,t.scope_key)=(i.sweep,i.scope)
), outcomes AS (
    INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at)
    SELECT sweep,scope,CASE WHEN repeated THEN 'partial' ELSE 'complete' END,observed_at
    FROM decisions WHERE repeated OR digest IS NULL
    ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,
        observed_at=EXCLUDED.observed_at,detail=NULL
), updated AS (
    UPDATE work_queue w SET
        state=CASE WHEN d.repeated OR d.digest IS NULL THEN 2 WHEN d.deadline IS NULL THEN 0 ELSE 1 END,
        token=CASE WHEN d.repeated THEN NULL ELSE d.token END,
        lease_until=CASE WHEN d.repeated OR d.deadline IS NULL THEN 0 ELSE greatest(w.lease_until+1,d.deadline) END
    FROM decisions d
    WHERE (w.sweep_id,w.scope_key,w.generation)=(d.sweep,d.scope,d.generation)
    RETURNING d.ordinal,d.repeated,CASE WHEN w.state=1 THEN w.lease_until END AS deadline
)
SELECT ordinal,repeated,deadline FROM updated ORDER BY ordinal";

const ADVANCE_ONE: &str = "
WITH input AS MATERIALIZED (
    SELECT $1::text AS sweep, $2::bytea AS scope, $3::bigint AS generation,
        $4::bigint AS observed_at, $5::bytea AS digest, $6::bytea AS token,
        $7::bigint AS deadline
), inserted AS (
    INSERT INTO work_tokens(sweep_id,scope_key,digest)
    SELECT sweep,scope,digest FROM input WHERE digest IS NOT NULL
    ON CONFLICT DO NOTHING RETURNING sweep_id,scope_key
), decisions AS MATERIALIZED (
    SELECT i.*, i.digest IS NOT NULL AND t.scope_key IS NULL AS repeated
    FROM input i LEFT JOIN inserted t ON (t.sweep_id,t.scope_key)=(i.sweep,i.scope)
), outcomes AS (
    INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at)
    SELECT sweep,scope,CASE WHEN repeated THEN 'partial' ELSE 'complete' END,observed_at
    FROM decisions WHERE repeated OR digest IS NULL
    ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,
        observed_at=EXCLUDED.observed_at,detail=NULL
), updated AS (
    UPDATE work_queue w SET
        state=CASE WHEN d.repeated OR d.digest IS NULL THEN 2 WHEN d.deadline IS NULL THEN 0 ELSE 1 END,
        token=CASE WHEN d.repeated THEN NULL ELSE d.token END,
        lease_until=CASE WHEN d.repeated OR d.deadline IS NULL THEN 0 ELSE greatest(w.lease_until+1,d.deadline) END
    FROM decisions d
    WHERE (w.sweep_id,w.scope_key,w.generation)=(d.sweep,d.scope,d.generation)
    RETURNING d.repeated,CASE WHEN w.state=1 THEN w.lease_until END AS deadline
)
SELECT repeated,deadline FROM updated";

pub(in super::super) async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[Input<'_>],
    outcomes: &mut [Outcome],
) -> Result<(), StoreError> {
    if inputs.len() == 1 {
        return advance_one(tx, inputs, outcomes).await;
    }
    let count = inputs.len();
    let mut sweeps = Vec::with_capacity(count);
    let mut scopes = Vec::with_capacity(count);
    let mut generations = Vec::with_capacity(count);
    let mut observed = Vec::with_capacity(count);
    let mut digests = Vec::with_capacity(count);
    let mut tokens = Vec::with_capacity(count);
    let mut deadlines = Vec::with_capacity(count);
    for input in inputs {
        let Item::Page(item, _) = input.item else {
            return Err(StoreError::Invalid("expected page in continuation group"));
        };
        let page = &item.page;
        sweeps.push(page.lease.sweep().as_str());
        scopes.push(input.scope.as_slice());
        generations.push(page.lease.generation());
        observed.push(page.observed_at_ms);
        digests.push(
            page.continuation_digest
                .as_ref()
                .map(|digest| digest.as_slice()),
        );
        tokens.push(page.next_token.as_deref());
        deadlines.push(
            item.keep_ms
                .filter(|_| !page.done)
                .map(|ms| kept_until(page, ms))
                .transpose()?,
        );
    }
    let rows: Vec<(i64, bool, Option<i64>)> = sqlx::query_as(ADVANCE)
        .bind(sweeps)
        .bind(scopes)
        .bind(generations)
        .bind(observed)
        .bind(digests)
        .bind(tokens)
        .bind(deadlines)
        .fetch_all(&mut **tx)
        .await
        .map_err(super::advance_error)?;
    if rows.len() != count || outcomes.len() != count {
        return Err(StoreError::StaleLease);
    }
    for (index, (outcome, (ordinal, repeated, deadline))) in
        outcomes.iter_mut().zip(rows).enumerate()
    {
        if usize::try_from(ordinal).ok() != index.checked_add(1) {
            return Err(StoreError::StaleLease);
        }
        outcome.repeated_token = repeated;
        outcome.keep_until = deadline;
    }
    Ok(())
}

async fn advance_one(
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[Input<'_>],
    outcomes: &mut [Outcome],
) -> Result<(), StoreError> {
    let input = inputs.first().ok_or(StoreError::StaleLease)?;
    let Item::Page(item, _) = input.item else {
        return Err(StoreError::Invalid("expected page in continuation group"));
    };
    let page = &item.page;
    let deadline = item
        .keep_ms
        .filter(|_| !page.done)
        .map(|ms| kept_until(page, ms))
        .transpose()?;
    let row: Option<(bool, Option<i64>)> = sqlx::query_as(ADVANCE_ONE)
        .bind(page.lease.sweep().as_str())
        .bind(input.scope.as_slice())
        .bind(page.lease.generation())
        .bind(page.observed_at_ms)
        .bind(
            page.continuation_digest
                .as_ref()
                .map(|digest| digest.as_slice()),
        )
        .bind(page.next_token.as_deref())
        .bind(deadline)
        .fetch_optional(&mut **tx)
        .await
        .map_err(super::advance_error)?;
    let Some((repeated, deadline)) = row else {
        return Err(StoreError::StaleLease);
    };
    let outcome = outcomes.first_mut().ok_or(StoreError::StaleLease)?;
    outcome.repeated_token = repeated;
    outcome.keep_until = deadline;
    Ok(())
}
