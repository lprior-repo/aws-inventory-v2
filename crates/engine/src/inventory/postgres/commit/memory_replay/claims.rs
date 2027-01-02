use super::as_item;
use crate::inventory::memory_queue::{LeaseChange, LeaseFence};
use crate::inventory::{
    BatchCounts, StoreError, SweepId, WorkCommit, WorkLease,
    work::{kept_until, transitions::encode_scope},
};
use inventory_core::inventory::ScopeKey;
use sqlx::{Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};

const CLAIM: &str = "WITH input AS (\
    SELECT * FROM UNNEST($2::bytea[],$3::bytea[],$4::bytea[],$5::bytea[],$6::bigint[],$7::bigint[],$8::bigint[]) \
    WITH ORDINALITY AS i(scope,token,bindings,context,observed_at,new_deadline,generation,ordinal)\
), claimed AS (\
    UPDATE inventory.work_queue w SET state=1,\
    generation=i.generation,authority_generation=i.generation,lease_until=i.new_deadline,\
    authority_complete=CASE WHEN w.state=0 AND (w.token IS NULL OR w.authority_complete=1) THEN 1 ELSE w.authority_complete END \
    FROM input i WHERE w.sweep_id=$1 AND w.scope_key=i.scope AND w.token IS NOT DISTINCT FROM i.token \
    AND w.bindings=i.bindings AND w.context=i.context AND \
    ((w.state=0 AND w.generation=i.generation-1) OR \
     (w.state=1 AND w.generation=i.generation AND w.authority_generation=w.generation \
      AND w.lease_until>i.observed_at AND i.new_deadline>=w.lease_until)) \
    RETURNING i.ordinal,w.scope_key,w.generation,w.lease_until\
) SELECT ordinal,scope_key,generation,lease_until FROM claimed ORDER BY ordinal";

pub(super) fn window_len(available: &[WorkCommit]) -> Result<usize, StoreError> {
    let mut scopes = BTreeSet::new();
    let mut counts = BatchCounts::default();
    let mut len = 0_usize;
    for work in available {
        if !scopes.insert(work.lease().scope()) {
            break;
        }
        match counts.try_add_work(work) {
            Ok(()) => {}
            Err(error) if len == 0 => return Err(error),
            Err(_) => break,
        }
        len = len.saturating_add(1);
        if as_item(work)
            .page()
            .is_some_and(|page| !page.children.is_empty())
        {
            break;
        }
    }
    if len == 0 {
        return Err(StoreError::Invalid("empty memory shadow claim window"));
    }
    Ok(len)
}

type Retained<'a> = (i64, i64, Option<&'a [u8]>);
type Kept<'a> = BTreeMap<&'a ScopeKey, Retained<'a>>;

fn validate_retained(lease: &WorkLease, prior: Option<Retained<'_>>) -> Result<(), StoreError> {
    if let Some((generation, deadline, token)) = prior
        && (generation != lease.generation()
            || deadline != lease.lease_until_ms
            || token != lease.token())
    {
        return Err(StoreError::Invalid("memory shadow retained lease mismatch"));
    }
    Ok(())
}

fn retain_pending<'a>(
    kept: &mut Kept<'a>,
    item: &'a WorkCommit,
    lease: &'a WorkLease,
) -> Result<(), StoreError> {
    if let WorkCommit::Page(page_item)
    | WorkCommit::PageWithExpectedChildren {
        item: page_item, ..
    } = item
        && !page_item.page.done
        && let Some(keep) = page_item.keep_ms
    {
        kept.insert(
            lease.scope(),
            (
                lease.generation(),
                kept_until(&page_item.page, keep)?,
                page_item.page.next_token.as_deref(),
            ),
        );
    }
    Ok(())
}

pub(super) fn validate_continuity(
    work: &[WorkCommit],
    fences: &[LeaseFence],
) -> Result<(), StoreError> {
    let mut kept = BTreeMap::new();
    let mut pending = fences.iter().peekable();
    for (offset, item) in work.iter().enumerate() {
        let (lease, _) = live_input(item)?;
        let prior = kept.remove(lease.scope());
        match pending.next_if(|r| r.offset == offset) {
            Some(fence) => validate_fence(lease, fence, &prior)?,
            None => validate_retained(lease, prior)?,
        }
        retain_pending(&mut kept, item, lease)?;
    }
    if pending.next().is_some() {
        return Err(StoreError::StaleLease);
    }
    if !kept.is_empty() {
        return Err(StoreError::Invalid(
            "memory shadow trace omits retained continuation",
        ));
    }
    Ok(())
}

fn validate_fence(
    lease: &WorkLease,
    fence: &LeaseFence,
    prior: &Option<Retained<'_>>,
) -> Result<(), StoreError> {
    if fence.generation != lease.generation() {
        return Err(StoreError::StaleLease);
    }
    match fence.change {
        LeaseChange::Reclaim { previous, retained } => {
            if retained != prior.is_some()
                || previous < 0
                || fence.generation <= previous.saturating_add(i64::from(!retained))
                || prior.is_some_and(|(generation, _, token)| {
                    generation != previous || token != lease.token()
                })
            {
                return Err(StoreError::StaleLease);
            }
        }
        LeaseChange::Renew {
            previous_until,
            until,
        } => {
            if previous_until >= until
                || until != lease.lease_until_ms
                || *prior != Some((fence.generation, previous_until, lease.token()))
            {
                return Err(StoreError::StaleLease);
            }
        }
    }
    Ok(())
}

pub(super) async fn apply_fence(
    tx: &mut Transaction<'_, Postgres>,
    lease: &WorkLease,
    fence: &LeaseFence,
) -> Result<(), StoreError> {
    let scope = encode_scope(lease.scope())?;
    let result = match fence.change {
        LeaseChange::Renew { previous_until, until } => sqlx::query(
            "UPDATE inventory.work_queue SET lease_until=$3 \
             WHERE sweep_id=$1 AND scope_key=$2 AND state=1 AND generation=$4 \
             AND authority_generation=generation AND lease_until=$5 AND token IS NOT DISTINCT FROM $6",
        )
        .bind(lease.sweep().as_str())
        .bind(scope)
        .bind(until)
        .bind(fence.generation)
        .bind(previous_until)
        .bind(lease.token())
        .execute(&mut **tx)
        .await?,
        LeaseChange::Reclaim { previous, retained } => sqlx::query(
        "UPDATE inventory.work_queue SET state=0,generation=$3,lease_until=0 \
         WHERE sweep_id=$1 AND scope_key=$2 AND generation=$4 AND state=$5 \
         AND (state=0 OR authority_generation=generation)",
    )
    .bind(lease.sweep().as_str())
    .bind(scope)
    .bind(fence.generation.checked_sub(1).ok_or(StoreError::StaleLease)?)
    .bind(previous)
    .bind(i64::from(retained))
    .execute(&mut **tx)
    .await?,
    };
    if result.rows_affected() != 1 {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}

fn live_input(work: &WorkCommit) -> Result<(&WorkLease, i64), StoreError> {
    let lease = work.lease();
    let at = as_item(work).observed_at();
    if lease.generation() <= 0 || at < 0 || lease.lease_until_ms <= at {
        return Err(StoreError::StaleLease);
    }
    Ok((lease, at))
}

#[derive(Default)]
struct Inputs<'a> {
    scopes: Vec<Vec<u8>>,
    tokens: Vec<Option<&'a [u8]>>,
    bindings: Vec<&'a [u8]>,
    contexts: Vec<&'a [u8]>,
    observed: Vec<i64>,
    deadlines: Vec<i64>,
    generations: Vec<i64>,
}

impl<'a> Inputs<'a> {
    fn new(work: &'a [WorkCommit]) -> Result<Self, StoreError> {
        let mut input = Self::default();
        for item in work {
            let (lease, at) = live_input(item)?;
            input.scopes.push(encode_scope(lease.scope())?);
            input.tokens.push(lease.token());
            input.bindings.push(lease.bindings());
            input.contexts.push(lease.context());
            input.observed.push(at);
            input.deadlines.push(lease.lease_until_ms);
            input.generations.push(lease.generation());
        }
        Ok(input)
    }
}

pub(super) async fn acquire(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    work: &[WorkCommit],
) -> Result<Vec<WorkLease>, StoreError> {
    let input = Inputs::new(work)?;
    let rows = sqlx::query(CLAIM)
        .bind(sweep.as_str())
        .bind(&input.scopes)
        .bind(input.tokens)
        .bind(input.bindings)
        .bind(input.contexts)
        .bind(input.observed)
        .bind(input.deadlines)
        .bind(input.generations)
        .fetch_all(&mut **tx)
        .await?;
    if rows.len() != work.len() {
        return Err(StoreError::StaleLease);
    }
    rows.into_iter()
        .zip(work)
        .zip(input.scopes)
        .enumerate()
        .map(|(index, ((row, item_work), scope))| {
            let ordinal = usize::try_from(row.try_get::<i64, _>("ordinal")?)
                .map_err(|_| StoreError::StaleLease)?;
            let expected = item_work.lease();
            if ordinal.checked_sub(1) != Some(index)
                || row.try_get::<&[u8], _>("scope_key")? != scope.as_slice()
                || row.try_get::<i64, _>("generation")? != expected.generation()
                || row.try_get::<i64, _>("lease_until")? != expected.lease_until_ms
            {
                return Err(StoreError::StaleLease);
            }
            Ok(WorkLease {
                pending_work: None,
                coordinator: None,
                ..expected.clone()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
