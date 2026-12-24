mod claims;

use super::{TerminalMode, batching, locking, persist_and_drain};
use crate::inventory::postgres::{
    PgStore, accounts, completion, outbox,
    work::{self, seed},
};
use crate::inventory::{
    BatchCounts, ChangeStats, MemoryTrace, StoreError, SweepId, WorkCommit, WorkSpec,
    work::transitions::{encode_scope, put_text},
};
use inventory_core::inventory::{AccountId, ScopeOutcome};
use sqlx::{Connection, PgConnection, Postgres, Row, Transaction};
use tokio_util::sync::CancellationToken;

const TRACE_ITEMS: usize = 100_000;
const TRACE_BYTES: usize = 536_870_912;
const SEED_CHUNK: usize = 512;
// Keep each alternative independently indexable, including orphaned work.
const FRESH: &str = "SELECT NOT (\
    EXISTS(SELECT 1 FROM inventory.sweeps WHERE account=$1) OR \
    EXISTS(SELECT 1 FROM inventory.sweeps WHERE sweep_id=$2) OR \
    EXISTS(SELECT 1 FROM inventory.fleet_accounts WHERE account=$1) OR \
    EXISTS(SELECT 1 FROM inventory.resources WHERE account=$1) OR \
    EXISTS(SELECT 1 FROM inventory.resource_scopes WHERE account=$1) OR \
    EXISTS(SELECT 1 FROM inventory.scope_members WHERE account=$1) OR \
    EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$2) OR \
    EXISTS(SELECT 1 FROM inventory.work_queue WHERE scope_key>=$3 AND scope_key<$4) OR \
    EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$2) OR \
    EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE scope_key>=$3 AND scope_key<$4))";
const VERIFIED: &str = "SELECT \
    (SELECT completed FROM inventory.sweeps WHERE sweep_id=$1) AS published, \
    (SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state IN(0,1)) AS pending, \
    count(*) FILTER (WHERE outcome='complete') AS complete, \
    count(*) FILTER (WHERE outcome<>'complete' AND NOT (outcome='unobserved' AND detail IS NOT DISTINCT FROM $2)) AS incomplete, \
    (SELECT count(*) FROM (SELECT account,region,kind,id FROM inventory.resource_scopes WHERE observed_sweep=$1 GROUP BY account,region,kind,id) r) AS resources \
    FROM inventory.scope_outcomes WHERE sweep_id=$1";

enum PublishConnectionResult {
    Cancelled,
    Finished(Result<ChangeStats, StoreError>),
}

impl PgStore {
    /// Reject persisted account history before an expensive volatile scan.
    /// `publish_memory_shadow` rechecks this admission under its transaction locks.
    pub async fn validate_memory_shadow_account(
        &self,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        let mut lower = Vec::with_capacity(16);
        put_text(&mut lower, account.as_str())?;
        let mut upper = lower.clone();
        upper.push(u8::MAX);
        let fresh: bool = sqlx::query_scalar(FRESH)
            .bind(account.as_str())
            .bind("__memory_shadow_preflight__")
            .bind(lower)
            .bind(upper)
            .fetch_one(&self.pool)
            .await?;
        if !fresh {
            return Err(StoreError::Invalid(
                "memory shadow requires a fresh unfenced account and sweep",
            ));
        }
        Ok(())
    }

    /// Experimental complete-only shadow publication for an account with no
    /// persisted inventory history. The normal durable writer is unchanged.
    /// This replays existing per-page COPY/merge effects, not a bulk loader.
    /// Manifest start and explicit regional exclusions use the captured
    /// volatile sweep start timestamp.
    /// A transport failure at COMMIT is ambiguous; do not auto-replay.
    pub async fn publish_memory_shadow(
        &self,
        trace: MemoryTrace,
    ) -> Result<ChangeStats, StoreError> {
        self.publish_memory_shadow_with_cancel(trace, &CancellationToken::new())
            .await
    }

    /// Replay a complete volatile trace. Cancellation is honored until the
    /// final COMMIT starts; once COMMIT is in flight, await it and report its
    /// outcome because dropping that future would make the result ambiguous.
    pub async fn publish_memory_shadow_with_cancel(
        &self,
        mut trace: MemoryTrace,
        cancellation: &CancellationToken,
    ) -> Result<ChangeStats, StoreError> {
        let bounds = self.validate_shadow(&trace)?;
        let mut connection = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(StoreError::Cancelled),
            result = self.pool.acquire() => result?,
        };
        match self
            .publish_memory_shadow_on_connection(&mut connection, &mut trace, bounds, cancellation)
            .await
        {
            PublishConnectionResult::Cancelled => {
                // The helper has dropped its borrowed transaction before
                // returning, so this detaches only the interrupted socket.
                drop(connection.detach());
                Err(StoreError::Cancelled)
            }
            PublishConnectionResult::Finished(result) => result,
        }
    }

    async fn publish_memory_shadow_on_connection(
        &self,
        connection: &mut PgConnection,
        trace: &mut MemoryTrace,
        (first, last): (i64, i64),
        cancellation: &CancellationToken,
    ) -> PublishConnectionResult {
        let fsync = tokio::select! {
            biased;
            () = cancellation.cancelled() => return PublishConnectionResult::Cancelled,
            result = sqlx::query_scalar::<_, String>("SHOW fsync").fetch_one(&mut *connection) => match result {
                Ok(value) => value,
                Err(error) => return PublishConnectionResult::Finished(Err(error.into())),
            },
        };
        if fsync != "on" {
            return PublishConnectionResult::Finished(Err(StoreError::Invalid(
                "memory shadow durable publication requires fsync=on",
            )));
        }
        let begun = tokio::select! {
            biased;
            () = cancellation.cancelled() => return PublishConnectionResult::Cancelled,
            result = connection.begin_with("BEGIN ISOLATION LEVEL READ COMMITTED") => result,
        };
        let mut tx = match begun {
            Ok(tx) => tx,
            Err(error) => return PublishConnectionResult::Finished(Err(error.into())),
        };
        let prepared = tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(StoreError::Cancelled),
            result = async {
                // Same lock order as the normal commit plan. Its account-wide
                // retirement is safe only under the exclusive reference fence.
                let mut fences = locking::ShadowFences::acquire(&mut tx).await?;
                sqlx::query("SET LOCAL synchronous_commit=on")
                    .execute(&mut **fences.tx())
                    .await?;
                admit(
                    fences.tx(),
                    &trace.account,
                    &trace.sweep,
                    first,
                    trace.plan.as_ref().map(|plan| plan.selection().partition()),
                )
                .await?;
                if let Some(plan) = &trace.plan {
                    work::record_memory_plan(
                        fences.tx(),
                        &trace.sweep,
                        &trace.account,
                        plan,
                        &self.registry,
                    )
                    .await?;
                }
                let mut pending = outbox::Pending::default();
                let mut stats = self
                    .replay_shadow(&mut fences, trace, &mut pending, first)
                    .await?;
                let completed = completion::drain(
                    self,
                    fences.tx(),
                    &trace.sweep,
                    &trace.account,
                    last,
                    &mut pending,
                )
                .await?;
                completion::add(&mut stats, completed)?;
                verify(fences.tx(), trace).await?;
                pending.flush(fences.tx()).await?;
                Ok::<_, StoreError>(stats)
            } => result,
        };
        let stats = match prepared {
            Ok(stats) => stats,
            Err(StoreError::Cancelled) => {
                drop(tx);
                return PublishConnectionResult::Cancelled;
            }
            Err(error) => return PublishConnectionResult::Finished(Err(error)),
        };
        if cancellation.is_cancelled() {
            drop(tx);
            return PublishConnectionResult::Cancelled;
        }
        // Never race cancellation with COMMIT: cancellation during COMMIT
        // cannot establish whether PostgreSQL committed. Await its result.
        match tx.commit().await {
            Ok(()) => PublishConnectionResult::Finished(Ok(stats)),
            Err(error) => PublishConnectionResult::Finished(Err(error.into())),
        }
    }

    fn validate_shadow(&self, trace: &MemoryTrace) -> Result<(i64, i64), StoreError> {
        if self.registry.digest() != &trace.catalog_digest {
            return Err(StoreError::CatalogMismatch);
        }
        if trace.plan.as_ref().is_some_and(|plan| {
            plan.selection().selected_accounts().first() != Some(&trace.account)
                || plan.catalog_digest() != &trace.catalog_digest
                || plan.encoded_scopes().iter().any(|scope| {
                    crate::inventory::decode_scope_key(scope)
                        .map_or(true, |scope| !self.registry.allows(&scope))
                })
        }) {
            return Err(StoreError::Invalid(
                "memory shadow sweep plan does not match",
            ));
        }
        let summary = &trace.summary;
        if trace.seeds.is_empty()
            || [
                summary.partial_scopes,
                summary.failed_scopes,
                summary.inaccessible_scopes,
                summary.unsupported_scopes,
                summary.unobserved_scopes,
                summary.work_pending,
            ]
            .into_iter()
            .any(|count| count != 0)
        {
            return Err(StoreError::Invalid(
                "memory shadow requires complete collection",
            ));
        }
        let mut items = add_bound(0, trace.work.len(), TRACE_ITEMS)?;
        let mut bytes = 0;
        if let Some(plan) = &trace.plan {
            items = add_bound(items, plan.planned_count(), TRACE_ITEMS)?;
            for scope in plan.encoded_scopes() {
                bytes = add_bound(bytes, scope.len(), TRACE_BYTES)?;
            }
        }
        let mut prior = 0;
        for event in &trace.seeds {
            if event.before_item < prior
                || event.before_item > trace.work.len()
                || event.work.is_empty()
            {
                return Err(StoreError::Invalid(
                    "memory shadow seed offset or contents invalid",
                ));
            }
            prior = event.before_item;
            items = add_bound(items, event.work.len(), TRACE_ITEMS)?;
            for work in &event.work {
                work.validate_context()?;
                if work.scope().account() != &trace.account
                    || work.sweep() != &trace.sweep
                    || !self.registry.allows(work.scope())
                {
                    return Err(StoreError::Invalid(
                        "memory shadow contains a foreign or unknown seed",
                    ));
                }
                for len in [
                    encode_scope(work.scope())?.len(),
                    work.bindings.len(),
                    work.context.len(),
                    work.token.as_ref().map_or(0, Vec::len),
                    work.scope_member.as_ref().map_or(0, |id| id.as_str().len()),
                ] {
                    bytes = add_bound(bytes, len, TRACE_BYTES)?;
                }
            }
        }
        if trace.work.is_empty() && !only_excluded_seeds(trace, items)? {
            return Err(StoreError::Invalid(
                "memory shadow requires complete collection",
            ));
        }
        let mut first = trace.started_at_ms;
        let mut last = trace.started_at_ms;
        for item in &trace.work {
            BatchCounts::default().try_add_work(item)?;
            bytes = add_bound(bytes, item.payload_bytes()?, TRACE_BYTES)?;
            let input = as_item(item);
            if input.lease().scope().account() != &trace.account
                || input.lease().sweep() != &trace.sweep
                || !self.registry.allows(input.lease().scope())
                || matches!(input, batching::Item::Finish(finish)
                    if finish.outcome != ScopeOutcome::Complete
                        && !(finish.outcome == ScopeOutcome::Unobserved
                            && finish.detail.as_deref() == Some(WorkSpec::REGION_UNAVAILABLE_DETAIL)))
            {
                return Err(StoreError::Invalid(
                    "memory shadow contains foreign or incomplete work",
                ));
            }
            input.prepare(&self.registry)?;
            first = first.min(input.observed_at());
            last = last.max(input.observed_at());
        }
        claims::validate_continuity(&trace.work, &trace.lease_fences)?;
        Ok((first, last))
    }

    async fn replay_shadow(
        &self,
        fences: &mut locking::ShadowFences<'_, '_>,
        trace: &mut MemoryTrace,
        pending: &mut outbox::Pending,
        seed_at: i64,
    ) -> Result<ChangeStats, StoreError> {
        let work_count = trace.work.len();
        let mut seeds = trace.seeds.iter().peekable();
        let mut changes = trace.lease_fences.iter().peekable();
        let mut stats = ChangeStats::default();
        let mut offset = 0;
        let mut claim_windows = 0usize;
        while offset < work_count {
            seed_at_offset(fences.tx(), &trace.sweep, &mut seeds, offset, seed_at).await?;
            let next_seed = seeds.peek().map_or(work_count, |seed| seed.before_item);
            let available = trace
                .work
                .get_mut(offset..next_seed)
                .ok_or(StoreError::Invalid("invalid memory shadow claim window"))?;
            let len = claims::window_len(available)?;
            let window = available.get_mut(..len).ok_or(StoreError::Invalid(
                "invalid bounded memory shadow claim window",
            ))?;
            while let Some(change) = changes.next_if(|r| r.offset < offset.saturating_add(len)) {
                let item = change
                    .offset
                    .checked_sub(offset)
                    .and_then(|index| window.get(index))
                    .ok_or(StoreError::StaleLease)?;
                claims::apply_fence(fences.tx(), item.lease(), change).await?;
            }
            let leases = claims::acquire(fences.tx(), &trace.sweep, window).await?;
            claim_windows = claim_windows.saturating_add(1);
            for (work, lease) in window.iter_mut().zip(leases) {
                match work {
                    WorkCommit::Page(item) | WorkCommit::PageWithExpectedChildren { item, .. } => {
                        item.page.lease = lease
                    }
                    WorkCommit::Finish(item) => item.lease = lease,
                }
            }
            let continuing_window = window.iter().all(|work| {
                matches!(work, WorkCommit::Page(item) | WorkCommit::PageWithExpectedChildren { item, .. }
                    if !item.page.done && item.page.children.is_empty())
            });
            // Keep page persistence and advances in trace order. Populated
            // terminal pages share lease checks and lock planning, not writes:
            // different scopes can still update the same resource or facet.
            for group in window.chunk_by(|left, right| {
                continuing_window
                    || (is_empty_terminal(left) && is_empty_terminal(right))
                    || (is_populated_terminal(left) && is_populated_terminal(right))
            }) {
                let prepared = batching::Prepared::work(&self.registry, group)?;
                let mut plan = locking::Plan::new(&prepared);
                let Some(_drains) = plan.acquire_shadow(fences, &prepared).await? else {
                    return Err(StoreError::Invalid(
                        "memory shadow exclusive lock plan failed",
                    ));
                };
                // Future seed events are not admitted yet. Queue emptiness at
                // this point does not permit completion or an outbox flush.
                let Some(results) = persist_and_drain(
                    self,
                    fences.tx(),
                    &prepared,
                    &mut plan,
                    pending,
                    Vec::new(),
                    TerminalMode::Shadow,
                )
                .await?
                else {
                    return Err(StoreError::Invalid(
                        "memory shadow exclusive persistence failed",
                    ));
                };
                if results.len() != group.len()
                    || results.iter().any(|result| result.repeated_token)
                {
                    return Err(StoreError::Invalid(
                        "memory shadow missing result or repeated cursor",
                    ));
                }
                for result in results {
                    completion::add(&mut stats, result.stats)?;
                }
            }
            offset = offset
                .checked_add(len)
                .ok_or(StoreError::Invalid("memory shadow claim offset overflow"))?;
        }
        tracing::debug!(
            work_items = work_count,
            claim_statements = claim_windows,
            "memory shadow replay exact lease claim windows"
        );
        seed_at_offset(fences.tx(), &trace.sweep, &mut seeds, work_count, seed_at).await?;
        Ok(stats)
    }
}

fn only_excluded_seeds(trace: &MemoryTrace, items: usize) -> Result<bool, StoreError> {
    let seeds = || trace.seeds.iter().flat_map(|event| &event.work);
    if seeds().all(WorkSpec::is_region_unavailable) {
        return Ok(true);
    }
    let mut seen = std::collections::HashSet::new();
    seen.try_reserve(items)
        .map_err(|_| StoreError::Invalid("memory shadow seed index allocation failed"))?;
    Ok(seeds().all(|work| !seen.insert(work.scope()) || work.is_region_unavailable()))
}

fn add_bound(value: usize, next: usize, bound: usize) -> Result<usize, StoreError> {
    value
        .checked_add(next)
        .filter(|sum| *sum <= bound)
        .ok_or(StoreError::Invalid("memory shadow trace exceeds bounds"))
}

fn is_empty_terminal(item: &WorkCommit) -> bool {
    as_item(item)
        .page()
        .is_some_and(batching::is_empty_terminal_page)
}

fn is_populated_terminal(work: &WorkCommit) -> bool {
    matches!(work, WorkCommit::Page(item) | WorkCommit::PageWithExpectedChildren { item, .. }
            if item.page.done && item.page.children.is_empty() && !item.page.observations.is_empty())
}

fn as_item(item: &WorkCommit) -> batching::Item<'_> {
    match item {
        WorkCommit::Page(page) => batching::Item::Page(page, None),
        WorkCommit::PageWithExpectedChildren {
            item,
            expected_children,
        } => batching::Item::Page(item, Some(expected_children)),
        WorkCommit::Finish(finish) => batching::Item::Finish(finish),
    }
}

async fn admit(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
    sweep: &SweepId,
    at: i64,
    partition: Option<crate::inventory::SweepPartition>,
) -> Result<(), StoreError> {
    accounts::validate(tx, sweep, account, false).await?;
    accounts::active(tx, account, Some(sweep)).await?;
    let mut lower = Vec::with_capacity(16);
    put_text(&mut lower, account.as_str())?;
    let mut upper = lower.clone();
    upper.push(u8::MAX);
    let fresh: bool = sqlx::query_scalar(FRESH)
        .bind(account.as_str())
        .bind(sweep.as_str())
        .bind(lower)
        .bind(upper)
        .fetch_one(&mut **tx)
        .await?;
    if !fresh {
        return Err(StoreError::Invalid(
            "memory shadow requires a fresh unfenced account and sweep",
        ));
    }
    if let Some(partition) = partition {
        sqlx::query(
            "INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at) VALUES($1,$2,$3,$4)",
        )
        .bind(sweep.as_str())
        .bind(account.as_str())
        .bind(partition.as_str())
        .bind(at)
        .execute(&mut **tx)
        .await?;
    } else {
        sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES($1,$2,$3)")
            .bind(sweep.as_str())
            .bind(account.as_str())
            .bind(at)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn seed_at_offset<'a>(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    seeds: &mut std::iter::Peekable<impl Iterator<Item = &'a crate::inventory::MemorySeed>>,
    offset: usize,
    at: i64,
) -> Result<(), StoreError> {
    while seeds.peek().is_some_and(|seed| seed.before_item == offset) {
        let event = seeds
            .next()
            .ok_or(StoreError::Invalid("memory shadow seed cursor lost"))?;
        for chunk in event.work.chunks(SEED_CHUNK) {
            seed::insert(tx, sweep, chunk, at, true).await?;
        }
    }
    Ok(())
}

async fn verify(tx: &mut Transaction<'_, Postgres>, trace: &MemoryTrace) -> Result<(), StoreError> {
    let row = sqlx::query(VERIFIED)
        .bind(trace.sweep.as_str())
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .fetch_one(&mut **tx)
        .await?;
    let complete = u64::try_from(row.try_get::<i64, _>("complete")?)
        .map_err(|_| StoreError::Invalid("memory shadow returned negative complete count"))?;
    let resources = u64::try_from(row.try_get::<i64, _>("resources")?)
        .map_err(|_| StoreError::Invalid("memory shadow returned negative resource count"))?;
    if row.try_get::<i64, _>("published")? != 1
        || row.try_get::<i64, _>("pending")? != 0
        || row.try_get::<i64, _>("incomplete")? != 0
        || complete != trace.summary.complete_scopes
        || resources != trace.summary.resources_observed
    {
        return Err(StoreError::Invalid(
            "memory shadow durable summary did not match trace",
        ));
    }
    Ok(())
}
