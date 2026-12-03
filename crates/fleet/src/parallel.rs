//! CPU parallelism for a borrowed compiled catalog, without unsafe scopes,
//! leaked backing buffers, or reparsing the catalog for every account.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};
use inventory_fleet_core::{
    AccountOutcome, AccountReport, FleetPlan, FleetTotals, Shard, Target, TargetId,
};
use tokio_util::sync::CancellationToken;

use crate::{AccountRunner, FleetReport, orchestration::execute};

#[derive(Debug, thiserror::Error)]
pub enum ParallelError {
    #[error(transparent)]
    Plan(#[from] inventory_fleet_core::Error),
    #[error("fleet workers require a multi-thread Tokio runtime")]
    Runtime,
    #[error("could not start a fleet worker: {0}")]
    Start(#[from] std::io::Error),
    #[error("a fleet worker panicked; all sibling workers were cancelled and joined")]
    Panicked,
}

// Debug account-future frames exceed the platform's default worker stack.
#[cfg(debug_assertions)]
const DEBUG_ACCOUNT_WORKER_STACK_SIZE: usize = 8_388_608;

/// Run one bounded account stream on each scoped OS thread. Network/timer work
/// uses the caller's Tokio runtime; decoding and assembly can use multiple CPU
/// cores. Cancellation must be signalled through `cancel` from an independently
/// polled task. All workers are joined before this function returns.
pub async fn run_parallel(
    plan: &FleetPlan,
    shard: Shard,
    runner: &impl AccountRunner,
    cancel: CancellationToken,
) -> Result<FleetReport, ParallelError> {
    let handle = tokio::runtime::Handle::try_current().map_err(|_| ParallelError::Runtime)?;
    if handle.runtime_flavor() != tokio::runtime::RuntimeFlavor::MultiThread {
        return Err(ParallelError::Runtime);
    }
    tokio::task::block_in_place(|| {
        let mut report = scoped(plan, shard, runner, cancel, &handle)?;
        report.transport = runner.transport_report();
        report.aws_limits = runner.aws_limits_report();
        report.aws_limits.sort_unstable_by(|left, right| {
            left.bucket
                .cmp(&right.bucket)
                .then_with(|| left.throttles.cmp(&right.throttles))
                .then_with(|| left.requests.cmp(&right.requests))
        });
        Ok(report)
    })
}

fn scoped(
    plan: &FleetPlan,
    shard: Shard,
    runner: &impl AccountRunner,
    parent: CancellationToken,
    handle: &tokio::runtime::Handle,
) -> Result<FleetReport, ParallelError> {
    let started = Instant::now();
    let mut selected = Vec::new();
    selected
        .try_reserve_exact(plan.selected_count(shard))
        .map_err(inventory_fleet_core::Error::from)?;
    selected.extend(plan.selected(shard));
    let spec = plan.budget().spec();
    let workers = usize::from(spec.execution_workers.min(spec.active_accounts)).min(selected.len());
    if workers == 0 {
        return finish(plan, shard, started, selected.len(), Vec::new());
    }
    let queue = Queue {
        targets: &selected,
        next: AtomicUsize::new(0),
    };
    let cancel = parent.child_token();
    let groups = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        handles
            .try_reserve_exact(workers)
            .map_err(inventory_fleet_core::Error::from)?;
        let mut groups = Vec::new();
        groups
            .try_reserve_exact(workers)
            .map_err(inventory_fleet_core::Error::from)?;
        let mut first = None;
        for ordinal in 0..workers {
            let active = account_slots(
                usize::from(spec.active_accounts),
                selected.len(),
                workers,
                ordinal,
            )?;
            let queue = &queue;
            let token = cancel.clone();
            let builder = std::thread::Builder::new().name(format!("inventory-{ordinal}"));
            #[cfg(debug_assertions)]
            let builder = builder.stack_size(DEBUG_ACCOUNT_WORKER_STACK_SIZE);
            let spawned = builder.spawn_scoped(scope, move || {
                let mut guard = WorkerGuard {
                    cancel: token.clone(),
                    armed: true,
                };
                let rows = handle.block_on(worker(
                    queue,
                    active,
                    runner,
                    &token,
                    Duration::from_secs(u64::from(spec.account_timeout_seconds)),
                    Duration::from_secs(u64::from(spec.shutdown_grace_seconds)),
                ));
                if rows.is_ok() {
                    guard.armed = false;
                }
                rows
            });
            match spawned {
                Ok(worker) => handles.push(worker),
                Err(error) => {
                    cancel.cancel();
                    first = Some(ParallelError::Start(error));
                    break;
                }
            }
        }
        // The capacity is bounded by 64. The large result buffers are owned by
        // workers and transferred here without cloning account reports.
        for worker in handles {
            match worker.join() {
                Ok(Ok(rows)) => groups.push(rows),
                Ok(Err(error)) => {
                    cancel.cancel();
                    if first.is_none() {
                        first = Some(error.into());
                    }
                }
                Err(_) => {
                    cancel.cancel();
                    if first.is_none() {
                        first = Some(ParallelError::Panicked);
                    }
                }
            }
        }
        first.map_or(Ok(groups), Err)
    })?;
    finish(plan, shard, started, selected.len(), groups)
}

struct Queue<'a, 'target> {
    targets: &'a [&'target Target],
    next: AtomicUsize,
}

impl<'a, 'target> Queue<'a, 'target> {
    fn next(&self) -> Option<&'target Target> {
        let index = self.next.fetch_add(1, Ordering::Relaxed);
        self.targets.get(index).copied()
    }
}

async fn worker(
    queue: &Queue<'_, '_>,
    active: usize,
    runner: &impl AccountRunner,
    cancel: &CancellationToken,
    timeout: Duration,
    grace: Duration,
) -> inventory_fleet_core::Result<Vec<(TargetId, AccountReport)>> {
    let jobs = stream::iter(std::iter::from_fn(|| queue.next()))
        .map(|target| execute(target, runner, cancel, timeout, grace, active > 1))
        .buffer_unordered(active);
    tokio::pin!(jobs);
    let mut reports = Vec::new();
    while let Some(report) = jobs.next().await {
        if let Err(error) = reports.try_reserve(1) {
            cancel.cancel();
            // Continue polling admitted work through cooperative cancellation.
            while jobs.next().await.is_some() {}
            return Err(error.into());
        }
        tracing::info!(account = report.1.account, outcome = ?report.1.outcome, "fleet account settled");
        reports.push(report);
    }
    Ok(reports)
}

fn account_slots(
    total: usize,
    selected: usize,
    workers: usize,
    ordinal: usize,
) -> inventory_fleet_core::Result<usize> {
    let total = total.min(selected);
    let base = total
        .checked_div(workers)
        .ok_or(inventory_fleet_core::Error::Setting("zero workers"))?;
    let extra = usize::from(
        ordinal
            < total
                .checked_rem(workers)
                .ok_or(inventory_fleet_core::Error::Setting("zero workers"))?,
    );
    base.checked_add(extra)
        .ok_or(inventory_fleet_core::Error::Overflow(
            "worker account slots",
        ))
}

fn finish(
    plan: &FleetPlan,
    shard: Shard,
    started: Instant,
    selected: usize,
    groups: Vec<Vec<(TargetId, AccountReport)>>,
) -> Result<FleetReport, ParallelError> {
    let mut totals = FleetTotals::default();
    let mut accounts = Vec::new();
    accounts
        .try_reserve_exact(selected)
        .map_err(inventory_fleet_core::Error::from)?;
    for (id, report) in groups.into_iter().flatten() {
        let outcome = AccountOutcome::new(plan, id, report)?;
        totals.record(&outcome)?;
        accounts.push(outcome.into_report());
    }
    Ok(FleetReport::from_settled_accounts(
        plan, shard, selected, started, totals, accounts,
    ))
}

struct WorkerGuard {
    cancel: CancellationToken,
    armed: bool,
}
impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if self.armed {
            self.cancel.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_windows_sum_exactly_to_the_account_bound() -> Result<(), Box<dyn std::error::Error>> {
        for total in 1..=1024 {
            for workers in 1..=64.min(total) {
                let sum = (0..workers).try_fold(0_usize, |sum, i| {
                    account_slots(total, total, workers, i).and_then(|value| {
                        sum.checked_add(value)
                            .ok_or(inventory_fleet_core::Error::Overflow("test total"))
                    })
                })?;
                assert_eq!(sum, total);
            }
        }
        Ok(())
    }

    #[test]
    fn one_selected_account_never_uses_multiplexed_pages() {
        assert_eq!(account_slots(32, 1, 1, 0).ok(), Some(1));
        assert_eq!(account_slots(32, 2, 1, 0).ok(), Some(2));
    }
}
