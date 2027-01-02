mod arrays;
mod batching;
mod carry;
mod facet_write;
pub(super) mod facets;
mod grants;
mod grouped;
pub(super) mod keys;
pub(super) mod kind_rows;
pub(super) mod lifecycle;
mod locking;
#[cfg(feature = "memory-shadow")]
mod memory_replay;
mod queue;
pub(super) mod references;
pub(super) mod resource_write;
pub(super) mod resources;
mod scope_members;
mod tags;
mod target_changes;
mod validation;

use super::{PgStore, completion, outbox, references as reconciliation};
use crate::inventory::relation_permissions::{SourceAuthority, page_authority};
use crate::inventory::{
    BatchCommit, BatchFailure, ChangeStats, CommitResult, PageCommit, ScopeFinish, StoreError,
    SweepId, WorkBatchFailure, WorkCommit, WorkCommitResult, WorkLease,
};
use facets::Context;
use futures_util::FutureExt;
use grants::Grant;
use inventory_core::inventory::{
    Observation, ResourceId, ResourceKey, ScopeOutcome, UnresolvedReference,
};
use lifecycle::Drain;
use resources::State;
use sqlx::{Acquire, Postgres, Transaction};
use std::collections::{BTreeMap, BTreeSet};

const MAX_GROUPED_OBSERVATIONS: usize = 256;

impl PgStore {
    pub async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        Ok(self.commit(page, None, None).await?.0)
    }

    pub async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.commit(page, Some(expected_children), keep_ms).await
    }

    pub async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        let resolved_lease_ms = crate::inventory::work::keep_interval(lease_ms)?;
        self.commit(page, None, Some(resolved_lease_ms)).await
    }

    async fn commit(
        &self,
        page: PageCommit,
        expected_children: Option<Vec<inventory_core::inventory::ScopeKey>>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        let item = BatchCommit { page, keep_ms };
        let prepared = batching::Prepared::single_with_expected_children(
            &self.registry,
            &item,
            expected_children.as_deref(),
        )?;
        let outcome = self.execute_prepared::<batching::Single>(&prepared).await?;
        Ok(outcome.owned(item.page))
    }

    pub async fn commit_batch(
        &self,
        batch: Vec<BatchCommit>,
    ) -> Result<Vec<(CommitResult, Option<WorkLease>)>, BatchFailure> {
        if let Err(error) = crate::inventory::batch::validate(&batch) {
            return Err(BatchFailure::new(batch, error));
        }
        let outcomes = match self.execute::<batching::Many>(&batch).await {
            Ok(outcomes) => outcomes,
            Err(error) => return Err(BatchFailure::new(batch, error)),
        };
        Ok(outcomes
            .into_iter()
            .zip(batch)
            .map(|(outcome, item)| outcome.owned(item.page))
            .collect())
    }

    pub async fn verify_durable_batch(&self, batch: &[WorkCommit]) -> bool {
        let prepared = match batching::Prepared::work(&self.registry, batch) {
            Ok(prepared) => prepared,
            Err(_) => return false,
        };
        self.verify_durable(&prepared).await
    }

    pub async fn commit_work_batch(
        &self,
        batch: Vec<WorkCommit>,
    ) -> Result<Vec<WorkCommitResult>, WorkBatchFailure> {
        if let Err(error) = crate::inventory::batch::validate_work(&batch) {
            return Err(WorkBatchFailure::new(batch, error));
        }
        let prepared = match batching::Prepared::work(&self.registry, &batch) {
            Ok(prepared) => prepared,
            Err(error) => return Err(WorkBatchFailure::new(batch, error)),
        };
        let outcomes = match self.execute_prepared::<batching::Many>(&prepared).await {
            Ok(outcomes) => outcomes,
            Err(error) => return Err(WorkBatchFailure::new(batch, error)),
        };
        Ok(outcomes
            .into_iter()
            .zip(batch)
            .map(|(outcome, item)| outcome.work(item))
            .collect())
    }

    pub async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        crate::inventory::validation::validate_detail(detail)?;
        let item = ScopeFinish {
            lease,
            outcome,
            observed_at_ms,
            detail: detail.map(str::to_owned),
            carry_forward: None,
        };
        let prepared = batching::Prepared::prepare(
            &self.registry,
            std::iter::once(batching::Item::Finish(&item)),
        )?;
        Ok(self
            .execute_prepared::<batching::Single>(&prepared)
            .await?
            .stats)
    }

    pub async fn carry_forward_scope(
        &self,
        lease: WorkLease,
        previous_sweep: &SweepId,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        crate::inventory::validation::validate_detail(detail)?;
        let item = ScopeFinish {
            lease,
            outcome: ScopeOutcome::Complete,
            observed_at_ms,
            detail: detail.map(str::to_owned),
            carry_forward: Some(previous_sweep.clone()),
        };
        let prepared = batching::Prepared::prepare(
            &self.registry,
            std::iter::once(batching::Item::Finish(&item)),
        )?;
        Ok(self
            .execute_prepared::<batching::Single>(&prepared)
            .await?
            .stats)
    }

    pub async fn commit_pages(
        &self,
        pages: Vec<PageCommit>,
    ) -> Result<Vec<CommitResult>, StoreError> {
        let batch: Vec<_> = pages
            .into_iter()
            .map(|page| BatchCommit {
                page,
                keep_ms: None,
            })
            .collect();
        crate::inventory::batch::validate(&batch)?;
        let outcomes = self.execute::<batching::Many>(&batch).await?;
        Ok(outcomes
            .into_iter()
            .zip(batch)
            .map(|(outcome, item)| outcome.owned(item.page).0)
            .collect())
    }

    pub async fn commit_pages_keeping(
        &self,
        pages: Vec<PageCommit>,
        lease_ms: i64,
    ) -> Result<Vec<(CommitResult, Option<WorkLease>)>, StoreError> {
        let resolved_lease_ms = crate::inventory::work::keep_interval(lease_ms)?;
        let batch: Vec<_> = pages
            .into_iter()
            .map(|page| BatchCommit {
                page,
                keep_ms: Some(resolved_lease_ms),
            })
            .collect();
        crate::inventory::batch::validate(&batch)?;
        let outcomes = self.execute::<batching::Many>(&batch).await?;
        Ok(outcomes
            .into_iter()
            .zip(batch)
            .map(|(outcome, item)| outcome.owned(item.page))
            .collect())
    }

    async fn execute<C: batching::Collect>(
        &self,
        batch: &[BatchCommit],
    ) -> Result<C::Output, StoreError> {
        let prepared = batching::Prepared::new(&self.registry, batch)?;
        self.execute_prepared::<C>(&prepared).await
    }

    async fn execute_prepared<C: batching::Collect>(
        &self,
        prepared: &batching::Prepared<'_>,
    ) -> Result<C::Output, StoreError> {
        if prepared.inputs.is_empty() {
            return C::collect(Vec::new());
        }
        let mut plan = locking::Plan::new(prepared);
        for attempt in 0..locking::MAX_ATTEMPTS {
            if attempt == locking::MAX_ATTEMPTS.saturating_sub(1) {
                plan.fallback();
            }
            match self.try_commit::<C>(prepared, &mut plan).await {
                Ok(Some(outcomes)) => return Ok(outcomes),
                Ok(None) => continue,
                Err(error)
                    if error.is_retryable_transaction_abort()
                        && attempt < locking::MAX_ATTEMPTS.saturating_sub(1) =>
                {
                    plan.fallback()
                }
                Err(error) => return Err(error),
            }
        }
        Err(StoreError::Invalid("commit lock fallback was exhausted"))
    }

    async fn try_commit<C: batching::Collect>(
        &self,
        prepared: &batching::Prepared<'_>,
        plan: &mut locking::Plan,
    ) -> Result<Option<C::Output>, StoreError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await?;
        match self.write_prepared::<C>(&mut tx, prepared, plan).await {
            Ok(Some(outcome)) => {
                match tx.commit().await {
                    Ok(()) => Ok(Some(outcome)),
                    Err(error) => {
                        if self.verify_durable(prepared).await {
                            Ok(Some(outcome))
                        } else {
                            Err(error.into())
                        }
                    }
                }
            }
            result => {
                tx.rollback().await?;
                result
            }
        }
    }

    async fn verify_durable(&self, prepared: &batching::Prepared<'_>) -> bool {
        let Some(key) = prepared
            .inputs
            .iter()
            .filter_map(|input| input.item.page())
            .filter_map(|page| page.observations.first())
            .next()
            .map(|observation| observation.key())
        else {
            return false;
        };
        let mut tx = match self.pool.begin_with("BEGIN ISOLATION LEVEL READ COMMITTED").await {
            Ok(tx) => tx,
            Err(_) => return false,
        };
        let exists = sqlx::query("SELECT 1 FROM inventory.resources WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4")
            .bind(key.account.as_str())
            .bind(key.region.as_str())
            .bind(key.kind.as_str())
            .bind(key.id.as_str())
            .fetch_optional(&mut *tx)
            .await
            .is_ok_and(|row| row.is_some());
        let _ = tx.rollback().await;
        exists
    }

    async fn write_prepared<C: batching::Collect>(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        prepared: &batching::Prepared<'_>,
        plan: &mut locking::Plan,
    ) -> Result<Option<C::Output>, StoreError> {
        let Some(held) = plan.acquire(tx, prepared).await? else {
            return Ok(None);
        };
        let mut pending = outbox::Pending::default();
        let Some(outcomes) = persist_and_drain(
            (self, tx, prepared),
            plan,
            &mut pending,
            held.drains,
            TerminalMode::Durable,
        )
        .boxed()
        .await?
        else {
            return Ok(None);
        };
        pending.flush(tx).await?;
        let resolved_outcomes = C::collect(outcomes)?;
        if let Some(deferred) = held.deferred
            && !deferred.settle(tx).await?
        {
            plan.fallback();
            return Ok(None);
        }
        Ok(Some(resolved_outcomes))
    }
}

impl StoreError {
    #[must_use]
    pub fn is_retryable_transaction_abort(&self) -> bool {
        let Self::Postgres(sqlx::Error::Database(error)) = self else {
            return false;
        };
        matches!(error.code().as_deref(), Some("40P01" | "40001"))
    }
}

enum TerminalMode {
    Durable,
    #[cfg(feature = "memory-shadow")]
    Shadow,
}

async fn persist_and_drain(
    (store, tx, prepared): (
        &PgStore,
        &mut Transaction<'_, Postgres>,
        &batching::Prepared<'_>,
    ),
    plan: &mut locking::Plan,
    pending: &mut outbox::Pending,
    drains: Vec<Drain<'_>>,
    mode: TerminalMode,
) -> Result<Option<Vec<batching::Outcome>>, StoreError> {
    let Some(mut outcomes) = persist_batch((store, tx), prepared, plan, pending, mode).await?
    else {
        return Ok(None);
    };
    for drain in drains {
        let completed = completion::drain(
            store,
            tx,
            completion::Completion {
                sweep: drain.sweep,
                account: drain.account,
                at: drain.at,
            },
            pending,
        )
        .await?;
        let outcome = outcomes
            .get_mut(drain.last_index)
            .ok_or(StoreError::Invalid(
                "completion result index exceeds batch bounds",
            ))?;
        completion::add(&mut outcome.stats, &completed)?;
    }
    Ok(Some(outcomes))
}

async fn persist_batch(
    (store, tx): (&PgStore, &mut Transaction<'_, Postgres>),
    prepared: &batching::Prepared<'_>,
    plan: &mut locking::Plan,
    pending: &mut outbox::Pending,
    mode: TerminalMode,
) -> Result<Option<Vec<batching::Outcome>>, StoreError> {
    let durable = matches!(mode, TerminalMode::Durable);
    let empty_terminal = prepared.empty_terminal();
    if should_use_empty_terminal_pages(prepared, durable, empty_terminal) {
        return persist_empty_terminal_pages(tx, prepared).await;
    }
    let mixed_durable = durable && !empty_terminal;
    let minimum = store.config.copy_min_rows();
    let has_finishes = mixed_durable
        && prepared
            .inputs
            .iter()
            .any(|input| matches!(input.item, batching::Item::Finish(_)));
    let mut outcomes = Vec::with_capacity(prepared.inputs.len());
    for run in prepared.inputs.chunk_by(|a, b| {
        if empty_terminal || !mixed_durable {
            return empty_terminal;
        }
        if has_finishes && (a.can_group_terminal() || b.can_group_terminal()) {
            return a.can_group_terminal() && b.can_group_terminal();
        }
        a.can_group_page_writes(minimum) && b.can_group_page_writes(minimum)
    }) {
        if let Some(group) =
            persist_grouped_run((store, tx), run, minimum, mixed_durable, pending).await?
        {
            outcomes.extend(group);
            continue;
        }
        let defer_queue = empty_terminal
            || (run.len() > 1 && run.iter().all(batching::Input::can_group_terminal));
        for input in run {
            let Some(outcome) = persist_one((store, tx), input, plan, pending, defer_queue).await?
            else {
                return Ok(None);
            };
            outcomes.push(outcome);
        }
        if !defer_queue {
            continue;
        }
        if empty_terminal {
            queue::advance_empty(tx, prepared).await?;
        } else {
            queue::advance_terminal_run(tx, run).await?;
        }
    }
    Ok(Some(outcomes))
}

fn should_use_empty_terminal_pages(
    prepared: &batching::Prepared<'_>,
    durable: bool,
    empty_terminal: bool,
) -> bool {
    if !durable {
        return false;
    }
    if !empty_terminal
        && !matches!(prepared.inputs.as_slice(), [input] if input.can_group_terminal())
    {
        return false;
    }
    if prepared
        .inputs
        .iter()
        .any(|input| input.child_scope_evidence)
    {
        return false;
    }
    prepared
        .inputs
        .iter()
        .all(|input| matches!(input.item, batching::Item::Page(_, _)))
}

async fn persist_grouped_run(
    (store, tx): (&PgStore, &mut Transaction<'_, Postgres>),
    run: &[batching::Input<'_>],
    minimum: usize,
    mixed_durable: bool,
    pending: &mut outbox::Pending,
) -> Result<Option<Vec<batching::Outcome>>, StoreError> {
    if !(mixed_durable && run.len() > 1 && groupable_page_batch(run, minimum)) {
        return Ok(None);
    }
    grouped::persist(store, tx, run, pending).await
}

async fn persist_empty_terminal_pages(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &batching::Prepared<'_>,
) -> Result<Option<Vec<batching::Outcome>>, StoreError> {
    let mut outcomes = Vec::with_capacity(prepared.inputs.len());
    for input in &prepared.inputs {
        let batching::Item::Page(item, _) = input.item else {
            return Err(StoreError::Invalid(
                "empty terminal page batch contains a finish",
            ));
        };
        crate::inventory::work::ownership_scope_bytes(
            item.page.lease.scope(),
            item.page.lease.bindings(),
        )?;
        outcomes.push(batching::Outcome {
            stats: ChangeStats::default(),
            repeated_token: false,
            keep_until: None,
        });
    }
    queue::advance_empty(tx, prepared).await?;
    Ok(Some(outcomes))
}

fn groupable_page_batch(inputs: &[batching::Input<'_>], copy_min_rows: usize) -> bool {
    let mut observation_count = 0_usize;
    for input in inputs {
        if !input.can_group_page_writes(copy_min_rows) {
            return false;
        }
        let Some(page) = input.item.page() else {
            return false;
        };
        observation_count = match observation_count.checked_add(page.observations.len()) {
            Some(count) if count <= MAX_GROUPED_OBSERVATIONS => count,
            Some(_) | None => return false,
        };
    }
    true
}

async fn persist_one(
    (store, tx): (&PgStore, &mut Transaction<'_, Postgres>),
    input: &batching::Input<'_>,
    plan: &mut locking::Plan,
    pending: &mut outbox::Pending,
    defer_queue: bool,
) -> Result<Option<batching::Outcome>, StoreError> {
    let outcome = match input.item {
        batching::Item::Page(item, _) => {
            let Some(stats) =
                persist((store, tx), &item.page, &input.direct, plan, pending).await?
            else {
                return Ok(None);
            };
            let (repeated_token, keep_until) = if defer_queue {
                (false, None)
            } else {
                advance(tx, input, item.keep_ms).await?
            };
            batching::Outcome {
                stats,
                repeated_token,
                keep_until,
            }
        }
        batching::Item::Finish(item) => {
            let carried_at = if let Some(previous_sweep) = &item.carry_forward {
                Some(carry::persist(tx, item, previous_sweep).await?)
            } else {
                None
            };
            if let Some((owner, coverage)) = input.tag_finish {
                tags::finish(tx, owner, coverage, item).await?;
            }
            if !defer_queue {
                super::work::finish(
                    tx,
                    &item.lease,
                    item.outcome,
                    carried_at.unwrap_or(item.observed_at_ms),
                    item.detail.as_deref(),
                )
                .await?;
            }
            batching::Outcome {
                stats: ChangeStats::default(),
                repeated_token: false,
                keep_until: None,
            }
        }
    };
    Ok(Some(outcome))
}

async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    input: &batching::Input<'_>,
    keep_ms: Option<i64>,
) -> Result<(bool, Option<i64>), StoreError> {
    let batching::Item::Page(item, _) = input.item else {
        return Err(StoreError::Invalid("expected page in durable advance"));
    };
    let page = &item.page;
    queue::children(tx, page).await?;
    let deadline = keep_ms
        .filter(|_| !page.done)
        .map(|lease_ms| crate::inventory::work::kept_until(page, lease_ms));
    let bound = deadline
        .as_ref()
        .and_then(|until| until.as_ref().ok().copied());
    let (repeated, persisted_until) = queue::advance(tx, page, bound).await?;
    if !repeated {
        deadline.transpose()?;
    }
    Ok((repeated, persisted_until))
}

async fn persist(
    (store, tx): (&PgStore, &mut Transaction<'_, Postgres>),
    page: &PageCommit,
    direct: &[(UnresolvedReference, ResourceId)],
    plan: &mut locking::Plan,
    pending: &mut outbox::Pending,
) -> Result<Option<ChangeStats>, StoreError> {
    let context = Context::new(&store.registry, page, direct)?;
    let mut states = resources::states(page);
    resources::load(tx, &mut states, &context).await?;
    let grants = apply(&context, &mut states)?;
    resources::load_changed(tx, &mut states, &context).await?;
    for state in states.values_mut().filter(|state| state.facet_changed) {
        resources::prepare(state, page.observed_at_ms)?;
    }
    if !plan.covers(&states) {
        return Ok(None);
    }
    let unchanged = target_changes::unchanged(tx, &store.registry, &states).await?;
    write(tx, &context, &states, &grants, store.config.copy_min_rows()).await?;
    let tags = tags::persist(tx, page).await?;
    scope_members::persist(tx, page, &context.identity.source).await?;
    pending.enqueue(&projection(&states, tags));
    let changed: Vec<_> = states
        .values()
        .filter(|state| state.facet_changed)
        .map(|state| state.key)
        .collect();
    let mut stats = stats(&states)?;
    stats.edges_changed =
        reconciliation::reconcile(store, tx, &changed, &unchanged, pending).await?;
    Ok(Some(stats))
}

fn apply<'a>(
    context: &Context<'a>,
    states: &mut BTreeMap<&'a ResourceKey, State<'a>>,
) -> Result<Vec<Grant<'a>>, StoreError> {
    let authority = page_authority(
        context.registry,
        &context.page.lease,
        &context.identity.source,
    )?;
    let mut grants = Vec::new();
    for observation in &context.page.observations {
        let source = authority
            .as_ref()
            .map(|auth| auth.source(observation))
            .transpose()?;
        let state = states
            .get_mut(observation.key())
            .ok_or(StoreError::Invalid("resource key is absent"))?;
        observe(context, state, observation, source.as_ref(), &mut grants)?;
    }
    Ok(grants)
}

fn observe<'a>(
    context: &Context<'a>,
    state: &mut State<'a>,
    observation: &'a Observation,
    authority: Option<&SourceAuthority<'_, '_>>,
    grants: &mut Vec<Grant<'a>>,
) -> Result<(), StoreError> {
    if facets::replace(&mut state.facets, context, observation, authority)? {
        state.facet_changed = true;
        if let Some(present_authority) = authority {
            grants::collect(context, observation, present_authority, grants)?;
        }
    }
    Ok(())
}

async fn write(
    tx: &mut Transaction<'_, Postgres>,
    context: &Context<'_>,
    states: &BTreeMap<&ResourceKey, State<'_>>,
    grants: &[Grant<'_>],
    copy_min_rows: usize,
) -> Result<(), StoreError> {
    if states.is_empty() {
        return Ok(());
    }
    let direct = if changed_rows(states) >= copy_min_rows
        && states
            .values()
            .all(|state| !state.facet_changed || state.old_hash.is_none())
    {
        try_direct(tx, context, states).await?
    } else {
        false
    };
    if !direct {
        resource_write::persist(
            tx,
            states,
            context.page,
            &context.identity.source,
            copy_min_rows,
        )
        .await?;
        kind_rows::persist(tx, context.registry, states, Some(copy_min_rows)).await?;
    }
    facet_write::persist(tx, states, context).await?;
    grants::persist(tx, grants, &context.identity.source).await?;
    references::persist(tx, context.registry, states).await
}

fn changed_rows(states: &BTreeMap<&ResourceKey, State<'_>>) -> usize {
    states
        .values()
        .filter_map(|state| state.prepared.as_ref())
        .filter(|row| row.content_changed)
        .count()
}

async fn try_direct(
    tx: &mut Transaction<'_, Postgres>,
    context: &Context<'_>,
    states: &BTreeMap<&ResourceKey, State<'_>>,
) -> Result<bool, StoreError> {
    let mut savepoint = tx.begin().await?;
    let direct = async {
        let changed: Vec<_> = states
            .values()
            .filter_map(|state| state.prepared.as_ref())
            .filter(|row| row.content_changed)
            .collect();
        resource_write::direct(
            &mut savepoint,
            &changed,
            context.page,
            &context.identity.source,
        )
        .await?;
        kind_rows::direct(&mut savepoint, context.registry, states).await
    }
    .await;
    match direct {
        Ok(()) => {
            savepoint.commit().await?;
            Ok(true)
        }
        Err(error) => {
            let unique = unique_violation(&error);
            savepoint.rollback().await?;
            if unique { Ok(false) } else { Err(error) }
        }
    }
}

fn unique_violation(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Postgres(sqlx::Error::Database(database))
            if database.code().as_deref() == Some("23505")
    )
}

fn projection<'a>(
    states: &BTreeMap<&'a ResourceKey, State<'a>>,
    tags: BTreeSet<&'a ResourceKey>,
) -> BTreeMap<&'a ResourceKey, bool> {
    let mut entries: BTreeMap<_, _> = tags.into_iter().map(|key| (key, false)).collect();
    for state in states.values().filter(|state| state.facet_changed) {
        entries.insert(state.key, false);
    }
    entries
}

fn stats(states: &BTreeMap<&ResourceKey, State<'_>>) -> Result<ChangeStats, StoreError> {
    stats_for(states.values())
}

fn stats_for<'a, 'b: 'a>(
    states: impl Iterator<Item = &'a State<'b>>,
) -> Result<ChangeStats, StoreError> {
    states
        .filter_map(|state| state.prepared.as_ref())
        .filter(|row| row.content_changed)
        .try_fold(ChangeStats::default(), |mut stats, row| {
            let counter = if row.new {
                &mut stats.resources_inserted
            } else {
                &mut stats.resources_changed
            };
            *counter = counter
                .checked_add(1)
                .ok_or(StoreError::Invalid("resource count overflow"))?;
            Ok(stats)
        })
}

#[cfg(test)]
mod tests;
