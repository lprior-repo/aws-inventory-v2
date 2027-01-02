mod store;

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::sync::{Mutex, MutexGuard};

use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use tokio_util::sync::CancellationToken;

use super::memory_queue::{LeaseFence, Queue, guard_cursor_progress};
use super::{
    AdmittedPage, BatchCommit, ChangeStats, CommitResult, InventoryStore, PageCommit,
    PreparedStage, SchemaRegistry, ScopeFinish, StageError, StageLimits, StoreError, SweepId,
    SweepPlan, SweepSummary, WorkCommit, WorkLease, WorkSpec, work::transitions::encode_scope,
};

/// Bounds both queue state and the retained, owned publication inputs.
/// Byte budgets count payload bytes; they do not represent process RSS.
#[derive(Clone, Copy, Debug)]
pub struct MemorySweepLimits {
    pub queue_scopes: NonZeroUsize,
    pub queue_tokens: NonZeroUsize,
    pub queue_bytes: NonZeroUsize,
    pub stage: StageLimits,
    pub seed_items: NonZeroUsize,
    pub seed_bytes: NonZeroUsize,
}

/// Account-local collection only. Never opens a SQL connection. The accepted
/// inputs are not durable or externally queryable until a separate publication.
pub struct MemorySweep {
    account: AccountId,
    registry: SchemaRegistry,
    limits: MemorySweepLimits,
    cancel: CancellationToken,
    state: Mutex<Option<Active>>,
}

struct Active {
    sweep: SweepId,
    started_at_ms: i64,
    plan: Option<SweepPlan>,
    queue: Queue,
    stage: StagedWork,
    seeds: Vec<MemorySeed>,
    lease_fences: Vec<LeaseFence>,
    seed_items: usize,
    seed_bytes: usize,
}

struct StagedWork(super::StagedWork);

impl StagedWork {
    fn new(account: AccountId, sweep: SweepId, limits: StageLimits) -> Self {
        Self(super::StagedWork::new(account, sweep, limits))
    }

    fn prepare(
        &mut self,
        item: WorkCommit,
        cancel: &CancellationToken,
    ) -> Result<PreparedStage<'_>, StageError> {
        let requires_progress = match &item {
            WorkCommit::Page(_) | WorkCommit::PageWithExpectedChildren { .. } => true,
            WorkCommit::Finish(finish) => finish.outcome == ScopeOutcome::Complete,
        };
        if requires_progress {
            guard_cursor_progress(item.lease().token())?;
        }
        self.0.prepare(item, cancel)
    }

    fn items(&self) -> Result<&[WorkCommit], StageError> {
        self.0.items()
    }

    fn into_items(self, cancel: &CancellationToken) -> Result<Vec<WorkCommit>, StageError> {
        self.0.into_items(cancel)
    }
}

/// Admission can happen between work commits, not just at scan start.
/// Replay seed input before the work item at this offset.
pub struct MemorySeed {
    pub(in crate::inventory) before_item: usize,
    pub(in crate::inventory) work: Vec<WorkSpec>,
}

/// Non-publication result from a terminal, uncancelled collection. Its caller
/// must still validate and atomically publish against the durable backend.
pub struct MemoryTrace {
    pub(in crate::inventory) account: AccountId,
    pub(in crate::inventory) sweep: SweepId,
    pub(in crate::inventory) started_at_ms: i64,
    pub(in crate::inventory) catalog_digest: [u8; 32],
    pub(in crate::inventory) plan: Option<SweepPlan>,
    pub(in crate::inventory) seeds: Vec<MemorySeed>,
    pub(in crate::inventory) lease_fences: Vec<LeaseFence>,
    pub(in crate::inventory) work: Vec<WorkCommit>,
    pub(in crate::inventory) summary: SweepSummary,
}

impl MemoryTrace {
    #[must_use]
    pub const fn account(&self) -> &AccountId {
        &self.account
    }

    #[must_use]
    pub const fn sweep(&self) -> &SweepId {
        &self.sweep
    }

    #[must_use]
    pub const fn started_at_ms(&self) -> i64 {
        self.started_at_ms
    }

    #[must_use]
    pub const fn catalog_digest(&self) -> &[u8; 32] {
        &self.catalog_digest
    }

    #[must_use]
    pub const fn summary(&self) -> SweepSummary {
        self.summary
    }

    #[must_use]
    pub fn work(&self) -> &[WorkCommit] {
        &self.work
    }

    #[must_use]
    pub fn seeds(&self) -> &[MemorySeed] {
        &self.seeds
    }
}

impl MemorySeed {
    #[must_use]
    pub fn work(&self) -> &[WorkSpec] {
        &self.work
    }
}

impl MemorySweep {
    fn start(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: Option<&SweepPlan>,
    ) -> Result<(), StoreError> {
        if account != &self.account {
            return Err(StoreError::AccountMismatch(
                account.clone(),
                Some(self.account.clone()),
            ));
        }
        if let Some(present_plan) = plan
            && (present_plan.selection().selected_accounts().first() != Some(account)
                || present_plan.catalog_digest() != self.registry.digest()
                || present_plan.encoded_scopes().iter().any(|scope| {
                    super::decode_scope_key(scope)
                        .map_or(true, |decoded| !self.registry.allows(&decoded))
                }))
        {
            return Err(StoreError::Invalid(
                "sweep plan does not match memory catalog",
            ));
        }
        let started_at_ms = now_ms()?;
        let mut state = self.lock()?;
        Active::start_at(&mut state, sweep, account, plan, self.limits, started_at_ms)
    }

    #[must_use]
    pub const fn new(
        account: AccountId,
        registry: SchemaRegistry,
        limits: MemorySweepLimits,
        cancel: CancellationToken,
    ) -> Self {
        Self {
            account,
            registry,
            limits,
            cancel,
            state: Mutex::new(None),
        }
    }

    pub fn admit_page<'a>(&'a self, page: &'a PageCommit) -> Result<AdmittedPage<'a>, StoreError> {
        self.registry.admit_page(page)
    }

    pub fn freeze(self) -> Result<MemoryTrace, StoreError> {
        let active = self
            .state
            .into_inner()
            .map_err(|_| StoreError::Invalid("memory sweep lock poisoned"))?
            .ok_or(StoreError::Invalid("memory sweep did not start"))?;
        let summary = active.summary()?;
        if summary.work_pending != 0 {
            return Err(StoreError::Invalid("memory sweep has unfinished work"));
        }
        let work = active.stage.into_items(&self.cancel).map_err(stage_error)?;
        Ok(MemoryTrace {
            account: self.account,
            sweep: active.sweep,
            started_at_ms: active.started_at_ms,
            catalog_digest: *self.registry.digest(),
            plan: active.plan,
            seeds: active.seeds,
            lease_fences: active.lease_fences,
            work,
            summary,
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Option<Active>>, StoreError> {
        self.state
            .lock()
            .map_err(|_| StoreError::Invalid("memory sweep lock poisoned"))
    }

    fn active<R>(
        &self,
        sweep: &SweepId,
        f: impl FnOnce(&mut Active) -> Result<R, StoreError>,
    ) -> Result<R, StoreError> {
        let mut state = self.lock()?;
        let active = state
            .as_mut()
            .filter(|active| &active.sweep == sweep)
            .ok_or(StoreError::Invalid("memory sweep identifier mismatch"))?;
        f(active)
    }

    fn page(
        &self,
        page: PageCommit,
        expected_children: Option<Vec<inventory_core::inventory::ScopeKey>>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.admit_page(&page)?;
        if let Some(present_expected_children) = &expected_children {
            crate::inventory::batch::validate_expected_children(&page, present_expected_children)?;
        }
        let sweep = page.lease.sweep().clone();
        self.active(&sweep, |active| {
            // The scheduler treats a stale lease as a benign lost race. Do
            // not put a sound staged prefix at risk for that rejected item.
            active.page(page, expected_children, keep_ms, &self.cancel)
        })
    }
}

fn now_ms() -> Result<i64, StoreError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| StoreError::Invalid("system clock precedes the Unix epoch"))?;
    i64::try_from(now.as_millis())
        .map_err(|_| StoreError::Invalid("system clock exceeds lease range"))
}

impl Active {
    fn active_state(
        active: &Self,
        sweep: &SweepId,
        plan: Option<&SweepPlan>,
    ) -> Result<(), StoreError> {
        if &active.sweep != sweep {
            return Err(StoreError::ActiveSweepConflict);
        }
        if active.plan.as_ref() == plan {
            Ok(())
        } else {
            Err(StoreError::Invalid("memory sweep plan does not match"))
        }
    }

    fn start_at(
        state: &mut Option<Self>,
        sweep: &SweepId,
        account: &AccountId,
        plan: Option<&SweepPlan>,
        limits: MemorySweepLimits,
        started_at_ms: i64,
    ) -> Result<(), StoreError> {
        if let Some(active) = state.as_ref() {
            return Self::active_state(active, sweep, plan);
        }
        let queue = Queue::new(
            sweep.clone(),
            account.clone(),
            limits.queue_scopes.get(),
            limits.queue_tokens.get(),
            limits.queue_bytes.get(),
        )?;
        *state = Some(Active {
            sweep: sweep.clone(),
            started_at_ms,
            plan: plan.cloned(),
            queue,
            stage: StagedWork::new(account.clone(), sweep.clone(), limits.stage),
            seeds: Vec::new(),
            lease_fences: Vec::new(),
            seed_items: 0,
            seed_bytes: 0,
        });
        Ok(())
    }

    fn page(
        &mut self,
        mut page: PageCommit,
        expected_children: Option<Vec<inventory_core::inventory::ScopeKey>>,
        keep_ms: Option<i64>,
        cancel: &CancellationToken,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        let (lease, fence) = self.prepare_lease(&page.lease, page.observed_at_ms)?;
        page.lease = lease;
        let item = BatchCommit { page, keep_ms };
        let staged_item = if let Some(present_expected_children) = expected_children {
            WorkCommit::PageWithExpectedChildren {
                item,
                expected_children: present_expected_children,
            }
        } else {
            WorkCommit::Page(item)
        };
        let staged = self
            .stage
            .prepare(staged_item, cancel)
            .map_err(stage_error)?;
        let next_item = match staged.item() {
            WorkCommit::Page(page_item)
            | WorkCommit::PageWithExpectedChildren {
                item: page_item, ..
            } => page_item,
            WorkCommit::Finish(_) => {
                return Err(StoreError::Invalid("memory stage work kind mismatch"));
            }
        };
        let (repeated_token, kept) = self.queue.advance(&next_item.page, next_item.keep_ms)?;
        let result = CommitResult::page_outcome(
            ChangeStats::default(),
            next_item.page.lease.generation(),
            next_item.page.done,
            repeated_token,
        );
        staged.commit();
        self.lease_fences.extend(fence);
        Ok((result, kept))
    }

    fn finish(
        &mut self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<ChangeStats, StoreError> {
        let (resolved_lease, fence) = self.prepare_lease(&lease, observed_at_ms)?;
        let staged = self
            .stage
            .prepare(
                WorkCommit::Finish(ScopeFinish {
                    lease: resolved_lease,
                    outcome,
                    observed_at_ms,
                    detail: detail.map(str::to_owned),
                    carry_forward: None,
                }),
                cancel,
            )
            .map_err(stage_error)?;
        let WorkCommit::Finish(item) = staged.item() else {
            return Err(StoreError::Invalid("memory stage work kind mismatch"));
        };
        self.queue.finish(
            &item.lease,
            item.observed_at_ms,
            item.outcome,
            item.detail.as_deref(),
        )?;
        staged.commit();
        self.lease_fences.extend(fence);
        Ok(ChangeStats::default())
    }

    fn prepare_lease(
        &mut self,
        lease: &WorkLease,
        observed_at: i64,
    ) -> Result<(WorkLease, Option<LeaseFence>), StoreError> {
        let offset = self.stage.items().map_err(stage_error)?.len();
        let current = self.queue.current_lease(lease, observed_at, offset)?;
        if current.1.is_some() {
            self.lease_fences
                .try_reserve(1)
                .map_err(|_| StoreError::Invalid("memory lease trace allocation failed"))?;
        }
        Ok(current)
    }

    fn summary(&self) -> Result<SweepSummary, StoreError> {
        let mut summary = self.queue.summary(&self.sweep)?;
        let unique: BTreeSet<_> = self
            .stage
            .items()
            .map_err(stage_error)?
            .iter()
            .filter_map(|item| match item {
                WorkCommit::Page(page)
                | WorkCommit::PageWithExpectedChildren { item: page, .. } => {
                    Some(&page.page.observations)
                }
                WorkCommit::Finish(_) => None,
            })
            .flatten()
            .map(inventory_core::inventory::Observation::key)
            .collect();
        summary.resources_observed = u64::try_from(unique.len())
            .map_err(|_| StoreError::Invalid("memory sweep resource count overflow"))?;
        Ok(summary)
    }

    fn seed(&mut self, works: &[WorkSpec], limits: &MemorySweepLimits) -> Result<(), StoreError> {
        let count = self
            .seed_items
            .checked_add(works.len())
            .filter(|count| *count <= limits.seed_items.get())
            .ok_or(StoreError::Invalid(
                "memory sweep seed item budget exceeded",
            ))?;
        let bytes = works.iter().try_fold(self.seed_bytes, seed_bytes)?;
        if bytes > limits.seed_bytes.get() {
            return Err(StoreError::Invalid(
                "memory sweep seed byte budget exceeded",
            ));
        }
        let offset = self.stage.items().map_err(stage_error)?.len();
        self.seeds
            .try_reserve(1)
            .map_err(|_| StoreError::Invalid("memory sweep seed trace allocation failed"))?;
        let mut work = Vec::new();
        work.try_reserve_exact(works.len())
            .map_err(|_| StoreError::Invalid("memory sweep seeds allocation failed"))?;
        work.extend_from_slice(works);
        self.queue.seed(works)?;
        self.seeds.push(MemorySeed {
            before_item: offset,
            work,
        });
        self.seed_items = count;
        self.seed_bytes = bytes;
        Ok(())
    }
}

fn seed_bytes(prior: usize, work: &WorkSpec) -> Result<usize, StoreError> {
    let scope = encode_scope(work.scope())?;
    [
        scope.len(),
        work.bindings.len(),
        work.context.len(),
        work.token.as_ref().map_or(0, Vec::len),
        work.scope_member.as_ref().map_or(0, |id| id.as_str().len()),
    ]
    .into_iter()
    .try_fold(prior, |sum, n| {
        sum.checked_add(n).ok_or(StoreError::Invalid(
            "memory sweep seed byte budget overflow",
        ))
    })
}

fn stage_error(error: StageError) -> StoreError {
    match error {
        StageError::Closed => StoreError::Invalid("memory sweep stage was discarded"),
        StageError::Cancelled => StoreError::Invalid("memory sweep stage was cancelled"),
        StageError::ForeignWork => StoreError::Invalid("memory sweep staged foreign work"),
        StageError::Items => StoreError::Invalid("memory sweep staged item budget exceeded"),
        StageError::Payload => StoreError::Invalid("memory sweep staged byte budget exceeded"),
        StageError::Capacity(_) => StoreError::Invalid("memory sweep staging allocation failed"),
        StageError::InvalidItem(invalid_item_error) => invalid_item_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_start_preserves_original_time_and_rejects_foreign_sweep() {
        let run = || -> Result<bool, StoreError> {
            let account = AccountId::parse("123456789012")?;
            let sweep = SweepId::new("initial".into())?;
            let other = SweepId::new("foreign".into())?;
            let one = NonZeroUsize::MIN;
            let limits = MemorySweepLimits {
                queue_scopes: one,
                queue_tokens: one,
                queue_bytes: one,
                stage: StageLimits {
                    items: one,
                    payload_bytes: one,
                },
                seed_items: one,
                seed_bytes: one,
            };
            let mut state = None;
            Active::start_at(&mut state, &sweep, &account, None, limits, 7)?;
            Active::start_at(&mut state, &sweep, &account, None, limits, 12)?;
            let conflict = Active::start_at(&mut state, &other, &account, None, limits, 15);
            Ok(matches!(conflict, Err(StoreError::ActiveSweepConflict))
                && state.is_some_and(|active| active.started_at_ms == 7 && active.sweep == sweep))
        };
        assert!(matches!(run(), Ok(true)));
    }
}
