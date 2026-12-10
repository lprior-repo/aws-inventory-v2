//! Admission, resume, and a draining commit decide queue emptiness under the
//! exclusive lifecycle fence. Other terminal transitions share the fence and
//! recheck emptiness under the settle latch, held through COMMIT; a recheck
//! that finds the queue empty retries fenced. A batch without a terminal
//! transition shares the fence without the latch: its own scopes stay pending.
//! Claims/release only move between pending states and cannot invalidate this
//! predicate.

use super::batching::Prepared;
use crate::inventory::postgres::lease;
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;

pub(super) struct Drain<'a> {
    pub sweep: &'a SweepId,
    pub account: &'a AccountId,
    pub at: i64,
    pub last_index: usize,
}

const TERMINAL: &str = "SELECT done OR EXISTS(SELECT 1 FROM work_tokens t \
    WHERE t.sweep_id=i.sweep AND t.scope_key=i.scope AND t.digest=i.digest) \
    FROM UNNEST($1::text[],$2::bytea[],$3::bytea[],$4::boolean[]) \
    WITH ORDINALITY i(sweep,scope,digest,done,ordinal) ORDER BY ordinal";

const DRAINS: &str = "WITH terminal AS MATERIALIZED (\
    SELECT * FROM UNNEST($2::text[],$3::bytea[]) t(sweep,scope)), \
    children AS MATERIALIZED (\
        SELECT DISTINCT ON (sweep,scope) sweep,scope,unavailable \
        FROM UNNEST($4::text[],$5::bytea[],$6::boolean[]) WITH ORDINALITY \
            c(sweep,scope,unavailable,ordinal) ORDER BY sweep,scope,ordinal) \
    SELECT sweep FROM UNNEST($1::text[]) s(sweep) \
    WHERE NOT EXISTS(SELECT 1 FROM work_queue w WHERE w.sweep_id=s.sweep AND w.state<>2 \
        AND NOT EXISTS(SELECT 1 FROM terminal t WHERE t.sweep=w.sweep_id AND t.scope=w.scope_key)) \
    AND NOT EXISTS(SELECT 1 FROM children c WHERE c.sweep=s.sweep AND NOT c.unavailable \
        AND NOT EXISTS(SELECT 1 FROM work_queue w WHERE w.sweep_id=c.sweep AND w.scope_key=c.scope))";

struct Transitions<'a> {
    candidates: BTreeMap<&'a str, Drain<'a>>,
    terminal_sweeps: Vec<&'a str>,
    terminal_scopes: Vec<&'a [u8]>,
    child_sweeps: Vec<&'a str>,
    child_scopes: Vec<Vec<u8>>,
    child_unavailable: Vec<bool>,
}

impl<'a> Transitions<'a> {
    fn new(prepared: &'a Prepared<'_>, terminal: Vec<bool>) -> Result<Self, StoreError> {
        if terminal.len() != prepared.inputs.len() {
            return Err(StoreError::Invalid(
                "terminal predicate count differs from input count",
            ));
        }
        let mut transitions = Self {
            candidates: BTreeMap::new(),
            terminal_sweeps: Vec::new(),
            terminal_scopes: Vec::new(),
            child_sweeps: Vec::new(),
            child_scopes: Vec::new(),
            child_unavailable: Vec::new(),
        };
        for (index, (input, terminal)) in prepared.inputs.iter().zip(terminal).enumerate() {
            let lease = input.item.lease();
            if terminal {
                transitions.terminal_sweeps.push(lease.sweep().as_str());
                transitions.terminal_scopes.push(input.scope.as_slice());
                transitions.candidates.insert(
                    lease.sweep().as_str(),
                    Drain {
                        sweep: lease.sweep(),
                        account: lease.scope().account(),
                        at: input.item.observed_at(),
                        last_index: index,
                    },
                );
            }
            for child in input
                .item
                .page()
                .into_iter()
                .flat_map(|page| &page.children)
            {
                // Seed INSERT keeps the first spec for a new scope.
                transitions.child_sweeps.push(child.sweep().as_str());
                transitions.child_scopes.push(encode_scope(child.scope())?);
                transitions
                    .child_unavailable
                    .push(child.is_region_unavailable());
            }
        }
        for (index, input) in prepared.inputs.iter().enumerate() {
            if let Some(candidate) = transitions
                .candidates
                .get_mut(input.item.lease().sweep().as_str())
            {
                candidate.at = input.item.observed_at();
                candidate.last_index = index;
            }
        }
        Ok(transitions)
    }

    async fn drained(&self, tx: &mut Transaction<'_, Postgres>) -> Result<Vec<String>, StoreError> {
        if self.candidates.is_empty() {
            return Ok(Vec::new());
        }
        let sweeps: Vec<_> = self.candidates.keys().copied().collect();
        Ok(sqlx::query_scalar(DRAINS)
            .bind(sweeps)
            .bind(&self.terminal_sweeps)
            .bind(&self.terminal_scopes)
            .bind(&self.child_sweeps)
            .bind(&self.child_scopes)
            .bind(&self.child_unavailable)
            .fetch_all(&mut **tx)
            .await?)
    }

    fn drains(mut self, drained: &[String]) -> Result<Vec<Drain<'a>>, StoreError> {
        drained
            .iter()
            .map(|sweep| {
                self.candidates
                    .remove(sweep.as_str())
                    .ok_or(StoreError::Invalid(
                        "draining sweep is absent from commit batch",
                    ))
            })
            .collect()
    }
}

pub(super) struct Deferred<'a>(Transitions<'a>);

impl Deferred<'_> {
    pub(super) async fn settle(
        &self,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<bool, StoreError> {
        if self.0.candidates.is_empty() {
            return Ok(true);
        }
        lease::settle(tx).await?;
        Ok(self.0.drained(tx).await?.is_empty())
    }
}

pub(super) enum Lifecycle<'a> {
    Decided(Vec<Drain<'a>>),
    Deferred(Deferred<'a>),
    Contended,
}

pub(super) async fn acquire<'a>(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &'a Prepared<'_>,
    fenced: bool,
) -> Result<Lifecycle<'a>, StoreError> {
    acquire_inner(tx, prepared, fenced, false).await
}

#[cfg(feature = "memory-shadow")]
pub(super) async fn acquire_shadow<'a>(
    fences: &mut super::locking::ShadowFences<'_, '_>,
    prepared: &'a Prepared<'_>,
) -> Result<Lifecycle<'a>, StoreError> {
    acquire_inner(fences.tx(), prepared, true, true).await
}

async fn acquire_inner<'a>(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &'a Prepared<'_>,
    fenced: bool,
    preheld: bool,
) -> Result<Lifecycle<'a>, StoreError> {
    let definite_transition = prepared.inputs.iter().any(|input| {
        input.item.done()
            || input
                .item
                .page()
                .is_some_and(|page| !page.children.is_empty())
    });
    if !definite_transition && !terminal(tx, prepared).await?.iter().any(|done| *done) {
        return Ok(Lifecycle::Decided(Vec::new()));
    }
    if !preheld {
        if fenced {
            lease::lock(tx).await?;
        } else {
            lease::lock_shared(tx).await?;
        }
    }
    // Fresh flags after the lifecycle wait include competing terminal commits.
    let transitions = Transitions::new(prepared, terminal(tx, prepared).await?)?;
    let drained = transitions.drained(tx).await?;
    if fenced {
        return Ok(Lifecycle::Decided(transitions.drains(&drained)?));
    }
    Ok(if drained.is_empty() {
        Lifecycle::Deferred(Deferred(transitions))
    } else {
        Lifecycle::Contended
    })
}

async fn terminal(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &Prepared<'_>,
) -> Result<Vec<bool>, StoreError> {
    if prepared.inputs.iter().all(|input| input.item.done()) {
        return Ok(vec![true; prepared.inputs.len()]);
    }
    let sweeps: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| input.item.lease().sweep().as_str())
        .collect();
    let scopes: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| input.scope.as_slice())
        .collect();
    let digests: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| {
            input
                .item
                .page()
                .and_then(|page| page.continuation_digest.as_ref())
                .map(|digest| digest.as_slice())
        })
        .collect();
    let done: Vec<_> = prepared
        .inputs
        .iter()
        .map(|input| input.item.done())
        .collect();
    Ok(sqlx::query_scalar(TERMINAL)
        .bind(sweeps)
        .bind(scopes)
        .bind(digests)
        .bind(done)
        .fetch_all(&mut **tx)
        .await?)
}
