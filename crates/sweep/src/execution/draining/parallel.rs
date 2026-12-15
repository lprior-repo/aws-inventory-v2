//! Scoped page schedulers borrow one validated catalog and one account context.
//! The page budget is partitioned, never multiplied. Worker-owned lease ledgers
//! outlive every thread, including panic paths; only the caller finalizes a sweep.
use super::*;
#[path = "parallel/activity.rs"]
mod activity;
pub(super) use activity::Activity;

// Debug page-worker futures exceed the platform's default thread stack.
#[cfg(debug_assertions)]
const DEBUG_PAGE_WORKER_STACK_SIZE: usize = 8_388_608;

pub(super) async fn run(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
    max_in_flight: usize,
    workers: usize,
) -> Result<SweepSummary, SweepError> {
    let handle = tokio::runtime::Handle::try_current()
        .map_err(|_| SweepError::InvalidConfig("account workers require a Tokio runtime"))?;
    if handle.runtime_flavor() != tokio::runtime::RuntimeFlavor::MultiThread {
        return Err(SweepError::InvalidConfig(
            "parallel account workers require a multi-thread Tokio runtime",
        ));
    }
    let widths = widths(max_in_flight, workers)?;
    let mut owned = Vec::new();
    owned.try_reserve_exact(widths.len())?;
    owned.resize_with(widths.len(), admission::Owned::default);
    let result = if context.bootstrap.cooperative_pages {
        Box::pin(cooperative(
            context,
            sweep,
            budget,
            exhausted,
            producer_complete,
            seed_duration_ms,
            &owned,
            &widths,
        ))
        .await
    } else {
        tokio::task::block_in_place(|| {
            scoped(
                context,
                sweep,
                budget,
                exhausted,
                producer_complete,
                seed_duration_ms,
                &owned,
                &widths,
                &handle,
            )
        })
    };
    // A panic can bypass the worker's async finalizer. All workers have joined,
    // so remaining leases can now be released without racing a live sibling.
    let release = stream::iter(&owned)
        .then(|ledger| settle_owned(context.store, ledger.take().into_iter()))
        .fold(Ok(()), |prior, next| async move { prior.and(next) });
    let released = tokio::time::timeout(context.bootstrap.shutdown_grace, release)
        .await
        .map_err(|_| SweepError::ShutdownIncomplete {
            phase: "worker final release",
        })?;
    match released {
        Ok(()) => result,
        Err(error) => {
            tracing::error!(worker_error = ?result.as_ref().err(), "account worker cleanup failed");
            Err(error)
        }
    }
}

async fn cooperative(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    owned: &[admission::Owned],
    widths: &[usize],
) -> Result<SweepSummary, SweepError> {
    use futures_util::FutureExt as _;
    let executor = context.bootstrap.executor;
    let activity = Activity::new(owned.len());
    let jobs = owned.iter().zip(widths).map(|(ledger, width)| {
        let activity = &activity;
        async move {
            let task = Box::pin(run_active(
                context,
                sweep,
                budget,
                exhausted,
                producer_complete,
                seed_duration_ms,
                Worker {
                    ledger,
                    all: owned,
                    concurrency: *width,
                    activity: Some(activity),
                },
            ));
            let result = std::panic::AssertUnwindSafe(task)
                .catch_unwind()
                .await
                .unwrap_or(Err(SweepError::WorkerPanicked));
            if result.is_err() {
                executor.cancel();
            }
            result
        }
    });
    let mut summary = SweepSummary::default();
    let mut failure = None;
    // Drain every partition before retiring any leases; preserve native worker
    // ordinal precedence rather than using whichever result arrives first.
    for result in futures_util::future::join_all(jobs).await {
        if let Err(error) = result.and_then(|next| add_writes(&mut summary, next)) {
            executor.cancel();
            record_failure(&mut failure, error);
        }
    }
    failure.map_or(Ok(summary), Err)
}

fn widths(max_in_flight: usize, workers: usize) -> Result<Vec<usize>, SweepError> {
    if workers == 0 || workers > max_in_flight {
        return Err(SweepError::InvalidConfig(
            "account worker count exceeds scheduler capacity",
        ));
    }
    let base = max_in_flight
        .checked_div(workers)
        .ok_or(SweepError::Operation(
            "account worker partition divisor is zero",
        ))?;
    let remainder = max_in_flight
        .checked_rem(workers)
        .ok_or(SweepError::Operation(
            "account worker partition divisor is zero",
        ))?;
    let mut widths = Vec::new();
    widths.try_reserve_exact(workers)?;
    for ordinal in 0..workers {
        widths.push(base.saturating_add(usize::from(ordinal < remainder)));
    }
    Ok(widths)
}

fn scoped(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
    owned: &[admission::Owned],
    widths: &[usize],
    handle: &tokio::runtime::Handle,
) -> Result<SweepSummary, SweepError> {
    let executor = context.bootstrap.executor;
    let activity = Activity::new(owned.len());
    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        workers.try_reserve_exact(owned.len())?;
        let mut failure = None;
        for (ordinal, (ledger, width)) in owned.iter().zip(widths).enumerate() {
            let activity = &activity;
            let builder = std::thread::Builder::new().name(format!("inventory-page-{ordinal}"));
            #[cfg(debug_assertions)]
            let builder = builder.stack_size(DEBUG_PAGE_WORKER_STACK_SIZE);
            let spawned = builder.spawn_scoped(scope, move || {
                let mut guard = CancelOnDrop::new(executor);
                let result = handle.block_on(run_active(
                    context,
                    sweep,
                    budget,
                    exhausted,
                    producer_complete,
                    seed_duration_ms,
                    Worker {
                        ledger,
                        all: owned,
                        concurrency: *width,
                        activity: Some(activity),
                    },
                ));
                if result.is_err() {
                    executor.cancel();
                }
                guard.armed = false;
                result
            });
            match spawned {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    executor.cancel();
                    tracing::error!(%error, "account execution worker could not start");
                    failure = Some(SweepError::WorkerStart(error));
                    break;
                }
            }
        }
        let mut summary = SweepSummary::default();
        for worker in workers {
            let result = match worker.join() {
                Ok(result) => result.and_then(|page| add_writes(&mut summary, page)),
                Err(_) => Err(SweepError::WorkerPanicked),
            };
            if let Err(error) = result {
                executor.cancel();
                record_failure(&mut failure, error);
            }
        }
        failure.map_or(Ok(summary), Err)
    })
}

fn record_failure(failure: &mut Option<SweepError>, error: SweepError) {
    let replace = match failure.as_ref() {
        None => true,
        Some(SweepError::ShutdownIncomplete { .. }) => false,
        Some(prior) => {
            prior.is_cancelled()
                || matches!(
                    error,
                    SweepError::ShutdownIncomplete { .. } | SweepError::WorkerPanicked
                )
        }
    };
    if replace {
        *failure = Some(error);
    }
}

async fn run_active(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
    worker: Worker<'_>,
) -> Result<SweepSummary, SweepError> {
    let activity = worker
        .activity
        .ok_or(SweepError::Operation("parallel worker activity missing"))?;
    let mut summary = SweepSummary::default();
    loop {
        let (next, again) = activity
            .settle(
                context.bootstrap.executor,
                run_worker(
                    context,
                    sweep,
                    budget,
                    exhausted,
                    producer_complete,
                    seed_duration_ms,
                    worker,
                ),
            )
            .await?;
        add_writes(&mut summary, next)?;
        if !again {
            return Ok(summary);
        }
    }
}

struct CancelOnDrop<'a> {
    executor: &'a ApiExecutor,
    armed: bool,
}

impl<'a> CancelOnDrop<'a> {
    fn new(executor: &'a ApiExecutor) -> Self {
        Self {
            executor,
            armed: true,
        }
    }
}

impl Drop for CancelOnDrop<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.executor.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions_preserve_the_exact_page_budget() -> Result<(), SweepError> {
        for concurrency in 1_usize..=128 {
            for workers in 1..=concurrency {
                let parts = widths(concurrency, workers)?;
                assert_eq!(parts.len(), workers);
                assert_eq!(parts.iter().sum::<usize>(), concurrency);
                assert!(parts.iter().all(|width| *width > 0));
                assert!(
                    parts
                        .iter()
                        .max()
                        .zip(parts.iter().min())
                        .is_some_and(|(maximum, minimum)| maximum.saturating_sub(*minimum) <= 1)
                );
            }
        }
        assert_eq!(widths(1_533, 8)?, [192, 192, 192, 192, 192, 191, 191, 191]);
        let many_workers = widths(4096, 65)?;
        assert_eq!(many_workers.iter().sum::<usize>(), 4096);
        Ok(())
    }

    #[test]
    fn invalid_partitions_fail_before_starting_workers() {
        for (pages, workers) in [(1, 0), (0, 1), (1, 2), (4096, 4097)] {
            assert!(widths(pages, workers).is_err());
        }
    }

    #[test]
    fn incomplete_cleanup_survives_sibling_panic_in_either_join_order() {
        for panic_first in [false, true] {
            let mut failure = None;
            let panic = SweepError::WorkerPanicked;
            let incomplete = SweepError::ShutdownIncomplete {
                phase: "page drain",
            };
            let errors = if panic_first {
                [panic, incomplete]
            } else {
                [incomplete, panic]
            };
            for error in errors {
                record_failure(&mut failure, error);
            }
            assert!(matches!(
                failure,
                Some(SweepError::ShutdownIncomplete {
                    phase: "page drain"
                })
            ));
        }
    }
}
