use super::as_item;
use crate::inventory::{
    BatchCounts, StoreError, SweepId, WorkCommit, WorkLease,
    work::{kept_until, transitions::encode_scope},
};
use sqlx::{Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};

const CLAIM: &str = "WITH input AS (\
    SELECT * FROM UNNEST($2::bytea[],$3::bytea[],$4::bytea[],$5::bytea[],$6::bigint[],$7::bigint[]) \
    WITH ORDINALITY AS i(scope,token,bindings,context,observed_at,new_deadline,ordinal)\
), claimed AS (\
    UPDATE inventory.work_queue w SET state=1,\
    generation=w.generation+CASE WHEN w.state=0 THEN 1 ELSE 0 END,\
    authority_generation=w.generation+CASE WHEN w.state=0 THEN 1 ELSE 0 END,\
    lease_until=CASE WHEN w.state=0 THEN i.new_deadline ELSE GREATEST(w.lease_until,i.new_deadline) END,\
    authority_complete=CASE WHEN w.state=0 AND (w.token IS NULL OR w.authority_complete=1) THEN 1 ELSE w.authority_complete END \
    FROM input i WHERE w.sweep_id=$1 AND w.scope_key=i.scope AND w.token IS NOT DISTINCT FROM i.token \
    AND w.bindings=i.bindings AND w.context=i.context AND \
    ((w.state=0 AND w.generation<9223372036854775807) OR \
     (w.state=1 AND w.authority_generation=w.generation AND w.lease_until>i.observed_at AND i.new_deadline>=w.lease_until)) \
    RETURNING i.ordinal,w.scope_key,w.generation,w.lease_until\
) SELECT ordinal,scope_key,generation,lease_until FROM claimed ORDER BY ordinal";

/// The caller slices at the next explicit seed before asking for a window.
/// A continuation can use the same scope only after its cursor has advanced.
/// Stop after a page that can admit children, even if those children appear
/// to be unrelated to the already-known scopes.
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

/// RAM release/expiry/reclaim is not represented in the trace. A retained
/// scope must carry its generation and next token into its next event. The
/// deadline may extend through renewal, but may not shorten. PostgreSQL still
/// owns generation and expiry admission.
pub(super) fn validate_continuity(work: &[WorkCommit]) -> Result<(), StoreError> {
    let mut kept = BTreeMap::new();
    for item in work {
        let lease = item.lease();
        let at = as_item(item).observed_at();
        if at < 0 || lease.lease_until_ms <= at {
            return Err(StoreError::StaleLease);
        }
        if let Some((generation, deadline, token)) = kept.remove(lease.scope())
            && (generation != lease.generation()
                || deadline > lease.lease_until_ms
                || token != lease.token())
        {
            return Err(StoreError::Invalid(
                "memory shadow cannot replay a reclaimed retained lease",
            ));
        }
        if let WorkCommit::Page(item) = item
            && !item.page.done
            && let Some(keep) = item.keep_ms
        {
            kept.insert(
                lease.scope(),
                (
                    lease.generation(),
                    kept_until(&item.page, keep)?,
                    item.page.next_token.as_deref(),
                ),
            );
        }
    }
    if !kept.is_empty() {
        return Err(StoreError::Invalid(
            "memory shadow trace omits retained continuation",
        ));
    }
    Ok(())
}

#[derive(Default)]
struct Inputs<'a> {
    scopes: Vec<Vec<u8>>,
    tokens: Vec<Option<&'a [u8]>>,
    bindings: Vec<&'a [u8]>,
    contexts: Vec<&'a [u8]>,
    observed: Vec<i64>,
    deadlines: Vec<i64>,
}

impl<'a> Inputs<'a> {
    fn new(work: &'a [WorkCommit]) -> Result<Self, StoreError> {
        let mut input = Self::default();
        for item in work {
            let lease = item.lease();
            let at = as_item(item).observed_at();
            let until = lease.lease_until_ms;
            if at < 0 || until <= at {
                return Err(StoreError::StaleLease);
            }
            input.scopes.push(encode_scope(lease.scope())?);
            input.tokens.push(lease.token());
            input.bindings.push(lease.bindings());
            input.contexts.push(lease.context());
            input.observed.push(at);
            input.deadlines.push(until);
        }
        Ok(input)
    }
}

/// Claim one bounded independent window in one round trip. An incomplete or
/// mismatched response aborts the entire outer transaction, including claims.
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
        .fetch_all(&mut **tx)
        .await?;
    if rows.len() != work.len() {
        return Err(StoreError::StaleLease);
    }
    rows.into_iter()
        .zip(work)
        .zip(input.scopes)
        .enumerate()
        .map(|(index, ((row, work), scope))| {
            let ordinal = usize::try_from(row.try_get::<i64, _>("ordinal")?)
                .map_err(|_| StoreError::StaleLease)?;
            if ordinal.checked_sub(1) != Some(index)
                || row.try_get::<&[u8], _>("scope_key")? != scope.as_slice()
            {
                return Err(StoreError::StaleLease);
            }
            let expected = work.lease();
            Ok(WorkLease {
                sweep: sweep.clone(),
                scope: expected.scope().clone(),
                generation: row.try_get("generation")?,
                token: expected.token.clone(),
                bindings: expected.bindings.clone(),
                context: expected.context.clone(),
                lease_until_ms: row.try_get("lease_until")?,
                pending_work: None,
                coordinator: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
