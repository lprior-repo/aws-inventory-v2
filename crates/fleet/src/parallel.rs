use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};
use inventory_fleet_core::{AccountOutcome, AccountReport, FleetPlan, FleetTotals, Shard, Target};
use tokio_util::sync::CancellationToken;

use crate::{
    AccountRunner, FleetReport,
    orchestration::{ExecutionLimits, execute},
    report::OrderedAccounts,
};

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

#[cfg(debug_assertions)]
const DEBUG_ACCOUNT_WORKER_STACK_SIZE: usize = 8_388_608;

fn worker_builder(ordinal: usize) -> std::thread::Builder {
    let mut builder = std::thread::Builder::new();
    builder = builder.name(format!("inventory-{ordinal}"));
    #[cfg(debug_assertions)]
    {
        builder = builder.stack_size(DEBUG_ACCOUNT_WORKER_STACK_SIZE);
    }
    builder
}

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
    let selected = selected_slots(plan, shard)?;
    let spec = plan.budget().spec();
    let workers = usize::from(spec.execution_workers.min(spec.active_accounts)).min(selected.len());
    if workers == 0 {
        return finish(plan, shard, started, selected);
    }
    let queue = Queue {
        targets: &selected,
        next: AtomicUsize::new(0),
    };
    let cancel = parent.child_token();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        handles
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
            let spawned = spawn_worker(
                scope,
                ordinal,
                WorkerContext {
                    queue: &queue,
                    cancel: &cancel,
                    handle,
                    runner,
                    limits: WorkerLimits {
                        timeout: Duration::from_secs(u64::from(spec.account_timeout_seconds)),
                        grace: Duration::from_secs(u64::from(spec.shutdown_grace_seconds)),
                    },
                },
                active,
            );
            match spawned {
                Ok(worker) => handles.push(worker),
                Err(error) => {
                    cancel.cancel();
                    first = Some(ParallelError::Start(error));
                    break;
                }
            }
        }
        join_workers(handles, &cancel, first)
    })?;
    finish(plan, shard, started, selected)
}

fn join_workers(
    handles: Vec<std::thread::ScopedJoinHandle<'_, inventory_fleet_core::Result<()>>>,
    cancel: &CancellationToken,
    mut first: Option<ParallelError>,
) -> Result<(), ParallelError> {
    for worker in handles {
        let error = match worker.join() {
            Ok(Ok(())) => continue,
            Ok(Err(error)) => error.into(),
            Err(_) => ParallelError::Panicked,
        };
        cancel.cancel();
        first.get_or_insert(error);
    }
    first.map_or(Ok(()), Err)
}

fn selected_slots(plan: &FleetPlan, shard: Shard) -> inventory_fleet_core::Result<Vec<Slot<'_>>> {
    let mut selected = Vec::new();
    selected.try_reserve_exact(plan.selected_count(shard))?;
    selected.extend(plan.selected(shard).map(|target| Slot {
        target,
        report: OnceLock::new(),
    }));
    Ok(selected)
}

struct Slot<'target> {
    target: &'target Target,
    report: OnceLock<AccountReport>,
}

struct Queue<'a, 'target> {
    targets: &'a [Slot<'target>],
    next: AtomicUsize,
}

impl Queue<'_, '_> {
    fn next(&self) -> Option<&Slot<'_>> {
        let index = self.next.fetch_add(1, Ordering::Relaxed);
        self.targets.get(index)
    }
}

struct WorkerLimits {
    timeout: Duration,
    grace: Duration,
}

struct WorkerContext<'a, 'target, R: AccountRunner> {
    queue: &'a Queue<'a, 'target>,
    cancel: &'a CancellationToken,
    handle: &'a tokio::runtime::Handle,
    runner: &'a R,
    limits: WorkerLimits,
}

fn spawn_worker<'scope, 'env: 'scope, 'target, R: AccountRunner>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    ordinal: usize,
    context: WorkerContext<'env, 'target, R>,
    active: usize,
) -> std::io::Result<std::thread::ScopedJoinHandle<'scope, inventory_fleet_core::Result<()>>> {
    let WorkerContext {
        queue,
        cancel,
        handle,
        runner,
        limits,
    } = context;
    worker_builder(ordinal).spawn_scoped(scope, move || {
        let mut guard = WorkerGuard {
            cancel,
            armed: true,
        };
        let rows = handle.block_on(worker(queue, active, runner, cancel, &limits));
        if rows.is_ok() {
            guard.armed = false;
        }
        rows
    })
}

async fn worker(
    queue: &Queue<'_, '_>,
    active: usize,
    runner: &impl AccountRunner,
    cancel: &CancellationToken,
    limits: &WorkerLimits,
) -> inventory_fleet_core::Result<()> {
    let jobs = stream::iter(std::iter::from_fn(|| queue.next()))
        .map(|slot| async move {
            let (_, report) = execute(
                slot.target,
                runner,
                cancel,
                ExecutionLimits {
                    timeout: limits.timeout,
                    grace: limits.grace,
                    multiplexed: active > 1,
                },
            )
            .await;
            tracing::info!(account = report.account, outcome = ?report.outcome, "fleet account settled");
            slot.report.set(report).map_err(|_| inventory_fleet_core::Error::DuplicateResult)
        })
        .buffer_unordered(active);
    tokio::pin!(jobs);
    while let Some(result) = jobs.next().await {
        if let Err(error) = result {
            cancel.cancel();
            while jobs.next().await.is_some() {}
            return Err(error);
        }
    }
    Ok(())
}

fn account_slots(
    total: usize,
    selected: usize,
    workers: usize,
    ordinal: usize,
) -> inventory_fleet_core::Result<usize> {
    let inner_total = total.min(selected);
    let base = inner_total
        .checked_div(workers)
        .ok_or(inventory_fleet_core::Error::Setting("zero workers"))?;
    let extra = usize::from(
        ordinal
            < inner_total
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
    slots: Vec<Slot<'_>>,
) -> Result<FleetReport, ParallelError> {
    let selected = slots.len();
    let mut totals = FleetTotals::default();
    let mut accounts = Vec::new();
    accounts
        .try_reserve_exact(selected)
        .map_err(inventory_fleet_core::Error::from)?;
    for slot in slots {
        let report = slot
            .report
            .into_inner()
            .ok_or(inventory_fleet_core::Error::UnknownTarget)?;
        let outcome = AccountOutcome::new(plan, slot.target.id(), report)?;
        totals.record(&outcome)?;
        accounts.push(outcome.into_report());
    }
    Ok(FleetReport::from_ordered_accounts(
        plan,
        OrderedAccounts {
            shard,
            selected,
            started,
            totals,
            accounts,
        },
    ))
}

struct WorkerGuard<T: std::borrow::Borrow<CancellationToken>> {
    cancel: T,
    armed: bool,
}
impl<T: std::borrow::Borrow<CancellationToken>> Drop for WorkerGuard<T> {
    fn drop(&mut self) {
        if self.armed {
            self.cancel.borrow().cancel();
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
    fn ordered_slot_fits_previous_target_and_worker_storage() {
        let old =
            size_of::<&Target>() + size_of::<(inventory_fleet_core::TargetId, AccountReport)>();
        assert!(size_of::<Slot<'_>>() <= old);
    }

    #[test]
    fn one_selected_account_never_uses_multiplexed_pages() {
        assert_eq!(account_slots(32, 1, 1, 0).ok(), Some(1));
        assert_eq!(account_slots(32, 2, 1, 0).ok(), Some(2));
    }
}

#[cfg(test)]
mod invariant_tests;
