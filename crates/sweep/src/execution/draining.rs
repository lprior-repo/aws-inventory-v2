#[path = "draining/seeding.rs"]
mod seeding;
pub(super) use seeding::*;
#[path = "draining/admission.rs"]
pub(super) mod admission;
#[path = "draining/settlement.rs"]
mod settlement;
pub(super) use settlement::settle_batch;
use settlement::settle_owned;
#[path = "draining/parallel.rs"]
mod parallel;

use super::*;

pub(super) fn narrow_regions(
    regions: Vec<Region>,
    requested: Option<RegionId>,
) -> Result<Vec<Region>, SweepError> {
    match requested {
        Some(requested) => regions
            .into_iter()
            .find(|region| region.as_str() == requested.as_str())
            .map(|region| vec![region])
            .ok_or(SweepError::Operation(
                "requested region is not returned by the reviewed enabled-region plan",
            )),
        None => Ok(regions),
    }
}

pub(super) async fn drain_work(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
) -> Result<SweepSummary, SweepError> {
    let executor = context.bootstrap.executor;
    let slice_exhausted = std::sync::atomic::AtomicBool::new(false);
    let machine_bound = super::descriptors::machine_bound(
        super::descriptors::soft_open_files(),
        super::descriptors::local_port_range(),
    );
    let workers = context
        .bootstrap
        .config
        .account_execution_workers
        .min(machine_bound);
    let mut summary = if workers == 1 {
        let owned = admission::Owned::default();
        run_worker(
            context,
            sweep,
            budget,
            &slice_exhausted,
            Worker {
                ledger: &owned,
                all: std::slice::from_ref(&owned),
                concurrency: machine_bound,
                activity: None,
            },
        )
        .await?
    } else {
        parallel::run(
            context,
            sweep,
            budget,
            &slice_exhausted,
            machine_bound,
            workers,
        )
        .await?
    };
    if executor.is_cancelled() {
        return Err(inventory_engine::limiter::ApiError::Cancelled.into());
    }
    let slice_exhausted = slice_exhausted.load(std::sync::atomic::Ordering::Relaxed);
    apply_persisted_summary(context.store, sweep, &mut summary, slice_exhausted).await?;
    Ok(summary)
}

#[derive(Clone, Copy)]
struct Worker<'a> {
    ledger: &'a admission::Owned,
    all: &'a [admission::Owned],
    concurrency: usize,
    activity: Option<&'a parallel::Activity>,
}

async fn run_worker(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    slice_exhausted: &std::sync::atomic::AtomicBool,
    worker: Worker<'_>,
) -> Result<SweepSummary, SweepError> {
    let executor = context.bootstrap.executor;
    let owned = worker.ledger;
    let activity = worker.activity;
    let work = scheduler::run(
        worker.concurrency,
        || may_claim(executor, budget, slice_exhausted),
        |limit| claim(context, sweep, owned, worker.all, limit),
        |admitted: Admitted| async move {
            let _permit = admitted.permit;
            let lease = admitted.lease;
            let id = admitted.id;
            owned
                .settle(
                    id,
                    lease,
                    || may_claim(executor, budget, slice_exhausted),
                    |lease, keep| async move {
                        let lease_for_renewal = lease.clone();
                        let result =
                            process_page_with_renewal(context, lease, lease_for_renewal, keep)
                                .await;
                        if let Some(activity) = activity
                            && result.as_ref().is_ok_and(|page| page.work_available)
                        {
                            activity.page_committed();
                        }
                        result
                    },
                )
                .await
        },
        |in_flight| owned.set_in_flight(in_flight),
    );
    settle_batch(
        context.store,
        executor,
        context.bootstrap.shutdown_grace,
        || owned.take(),
        async {
            let result = work.await;
            if result.is_err() {
                executor.cancel();
            }
            result
        },
    )
    .await
}
async fn process_page_with_renewal(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    lease: inventory_engine::inventory::WorkLease,
    renewal_lease: inventory_engine::inventory::WorkLease,
    keep: bool,
) -> Result<page::Paged, SweepError> {
    let delay_ms = u64::try_from(context.lease_ms / 3)
        .map_err(|_| SweepError::Operation("invalid lease heartbeat interval"))?
        .max(1);
    let interval = Duration::from_millis(delay_ms);
    let first_tick = tokio::time::Instant::now()
        .checked_add(interval)
        .ok_or(SweepError::Operation("lease heartbeat deadline overflow"))?;
    let mut ticker = tokio::time::interval_at(first_tick, interval);
    let process = page::process(context, lease, keep);
    tokio::pin!(process);
    let renew = async {
        loop {
            ticker.tick().await;
            match context
                .store
                .renew_lease(&renewal_lease, context.lease_ms)
                .await
            {
                Ok(()) => {}
                Err(error) => return Err(error),
            }
        }
    };
    tokio::pin!(renew);
    tokio::select! {
        biased;
        result = &mut process => result,
        renewed = &mut renew => match renewed {
            Err(error) => Err(SweepError::Store(error)),
            Ok(()) => Err(SweepError::Operation("lease heartbeat stopped unexpectedly")),
        },
    }
}

fn may_claim(
    executor: &ApiExecutor,
    budget: SliceBudget,
    slice_exhausted: &std::sync::atomic::AtomicBool,
) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if slice_exhausted.load(Relaxed) || executor.is_cancelled() {
        return false;
    }
    let Ok(now) = now_ms() else { return true };
    let exhausted = budget.exhausted(now);
    slice_exhausted.store(exhausted, Relaxed);
    !exhausted
}

async fn claim(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    owned: &admission::Owned,
    all_owned: &[admission::Owned],
    limit: u16,
) -> Result<Vec<Admitted>, SweepError> {
    let mut reservation =
        super::shared::reserve(context.page_slots, limit, context.bootstrap.executor).await?;
    let mut admitted = Vec::new();
    admitted.try_reserve_exact(usize::from(reservation.count))?;
    let leases = admission::claim_some(
        context.store,
        sweep,
        context.lease_ms,
        reservation.count,
        context.progress.enabled(),
    )
    .await?;
    context.bootstrap.metrics.claimed(leases.len());
    let (depth, in_flight) = admission::queue_report(
        leases.first().and_then(|lease| lease.pending_work()),
        all_owned.iter().fold(0_usize, |total, owned| {
            total.saturating_add(owned.in_flight())
        }),
        leases.len(),
    );
    context.progress.queue(depth, in_flight);
    if leases.len() > usize::from(reservation.count) {
        settle_owned(context.store, leases.into_iter()).await?;
        return Err(SweepError::Operation(
            "store returned more work than reserved",
        ));
    }
    for lease in leases {
        admitted.push(Admitted {
            id: owned.admit(&lease),
            lease,
            permit: reservation.split(),
        });
    }
    Ok(admitted)
}

struct Admitted {
    id: u64,
    lease: inventory_engine::inventory::WorkLease,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
}

pub(super) fn add_writes(
    summary: &mut SweepSummary,
    other: SweepSummary,
) -> Result<(), SweepError> {
    summary.resource_writes = summary
        .resource_writes
        .checked_add(other.resource_writes)
        .ok_or(SweepError::Operation("resource counter overflow"))?;
    Ok(())
}

pub(super) async fn apply_persisted_summary(
    store: &impl InventoryStore,
    sweep: &SweepId,
    summary: &mut SweepSummary,
    slice_exhausted: bool,
) -> Result<(), SweepError> {
    let stored = store.sweep_summary(sweep).await?;
    summary.rows = stored.resources_observed;
    summary.outcomes = ScopeOutcomes {
        complete: stored.complete_scopes,
        partial: stored.partial_scopes,
        inaccessible: stored.inaccessible_scopes,
        unsupported: stored.unsupported_scopes,
        failed: stored.failed_scopes,
        unobserved: stored.unobserved_scopes,
    };
    summary.scopes = scope_total(&summary.outcomes)?;
    record_pending(summary, stored.work_pending, slice_exhausted)?;
    Ok(())
}

fn record_pending(
    summary: &mut SweepSummary,
    pending: u64,
    slice_exhausted: bool,
) -> Result<(), SweepError> {
    if pending != 0 {
        if !slice_exhausted {
            return Err(SweepError::Operation(
                "sweep ended with active work; incomplete completion is not reportable",
            ));
        }
        summary.work_remaining = pending;
    }
    Ok(())
}

pub(super) fn scope_total(outcomes: &ScopeOutcomes) -> Result<u64, SweepError> {
    [
        outcomes.complete,
        outcomes.partial,
        outcomes.inaccessible,
        outcomes.unsupported,
        outcomes.failed,
        outcomes.unobserved,
    ]
    .into_iter()
    .try_fold(0_u64, |total, count| {
        total
            .checked_add(count)
            .ok_or(SweepError::Operation("persisted scope count overflow"))
    })
}

pub(super) fn now_ms() -> Result<i64, SweepError> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| SweepError::Operation("system clock precedes Unix epoch"))?;
    i64::try_from(duration.as_millis())
        .map_err(|_| SweepError::Operation("system time exceeds timestamp bound"))
}
