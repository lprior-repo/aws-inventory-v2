mod pages;

use super::super::batching::{Input, Item, Prepared};
use crate::inventory::StoreError;
use inventory_core::inventory::ScopeOutcome;
use sqlx::{Postgres, Transaction};

// Successful terminal pages clear their cursor but retain last_complete.
// Non-page finishes retain the cursor and update last_complete only for Complete.
// Both retain token history and authority-generation/prefix state. The final
// sweep drain runs in a later statement after both tables have changed.
const ADVANCE: &str = "WITH input AS MATERIALIZED (\
    SELECT * FROM UNNEST($1::text[],$2::bytea[],$3::bigint[],$4::bigint[],\
    $5::text[],$6::text[],$7::boolean[],$8::boolean[]) \
    i(sweep,scope,generation,observed_at,outcome,detail,clear_token,stamp_complete)), outcome AS (\
    INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail) \
    SELECT sweep,scope,outcome,observed_at,detail FROM input \
    ON CONFLICT(sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome,\
    observed_at=EXCLUDED.observed_at,detail=EXCLUDED.detail), updated AS (\
    UPDATE work_queue w SET state=2,lease_until=0,\
    token=CASE WHEN i.clear_token THEN NULL ELSE w.token END,\
    last_complete=CASE WHEN i.stamp_complete THEN i.observed_at ELSE w.last_complete END FROM input i \
    WHERE w.sweep_id=i.sweep AND w.scope_key=i.scope AND w.generation=i.generation \
    RETURNING 1) SELECT count(*) FROM updated";

pub(in super::super) async fn advance_empty(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &Prepared<'_>,
) -> Result<(), StoreError> {
    if let [input] = prepared.inputs.as_slice()
        && matches!(input.item, Item::Page(_, _))
        && input.can_group_terminal()
    {
        return pages::advance_one(tx, input).await;
    }
    if !prepared.empty_terminal() {
        return Err(StoreError::Invalid(
            "bulk terminal advance requires effect-free terminal inputs",
        ));
    }
    advance(tx, &prepared.inputs).await
}

pub(in super::super) async fn advance_terminal_run(
    tx: &mut Transaction<'_, Postgres>,
    run: &[Input<'_>],
) -> Result<(), StoreError> {
    if run.len() < 2 || !run.iter().all(Input::can_group_terminal) {
        return Err(StoreError::Invalid("invalid bulk terminal run"));
    }
    advance(tx, run).await
}

pub(in super::super) async fn advance_pages(
    tx: &mut Transaction<'_, Postgres>,
    run: &[Input<'_>],
) -> Result<(), StoreError> {
    if run.len() < 2
        || !run
            .iter()
            .all(|input| input.item.done() && input.can_group_page_writes(usize::MAX))
    {
        return Err(StoreError::Invalid("invalid grouped page run"));
    }
    pages::advance(tx, run).await
}

async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[Input<'_>],
) -> Result<(), StoreError> {
    if inputs
        .iter()
        .all(|input| matches!(input.item, Item::Page(_, _)))
    {
        return pages::advance(tx, inputs).await;
    }
    advance_mixed(tx, inputs).await
}

async fn advance_mixed(
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[Input<'_>],
) -> Result<(), StoreError> {
    let mut sweeps = Vec::with_capacity(inputs.len());
    let mut scopes = Vec::with_capacity(inputs.len());
    let mut generations = Vec::with_capacity(inputs.len());
    let mut observed = Vec::with_capacity(inputs.len());
    let mut outcomes = Vec::with_capacity(inputs.len());
    let mut details = Vec::with_capacity(inputs.len());
    let mut clear_tokens = Vec::with_capacity(inputs.len());
    let mut stamp_complete = Vec::with_capacity(inputs.len());
    for input in inputs {
        sweeps.push(input.item.lease().sweep().as_str());
        scopes.push(input.scope.as_slice());
        generations.push(input.item.lease().generation());
        observed.push(input.item.observed_at());
        let (outcome, detail, clear, stamp) = match input.item {
            Item::Page(_, _) => ("complete", None, true, false),
            Item::Finish(item) => (
                item.outcome.as_str(),
                item.detail.as_deref(),
                false,
                item.outcome == ScopeOutcome::Complete,
            ),
        };
        outcomes.push(outcome);
        details.push(detail);
        clear_tokens.push(clear);
        stamp_complete.push(stamp);
    }
    let count: i64 = sqlx::query_scalar(ADVANCE)
        .bind(sweeps)
        .bind(scopes)
        .bind(generations)
        .bind(observed)
        .bind(outcomes)
        .bind(details)
        .bind(clear_tokens)
        .bind(stamp_complete)
        .fetch_one(&mut **tx)
        .await?;
    if usize::try_from(count).ok() != Some(inputs.len()) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}
