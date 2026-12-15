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
#[path = "draining/slice_latch.rs"]
mod slice_latch;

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
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
) -> Result<SweepSummary, SweepError> {
    let executor = context.bootstrap.executor;
    let slice_exhausted = std::sync::atomic::AtomicBool::new(false);
    // Both worker count and any configured shared page budget apply.
    let max_in_flight = shared::scheduler_width(context.page_slots);
    let workers = context
        .bootstrap
        .config
        .account_execution_workers
        .min(max_in_flight);
    // One line per drain: a sweep that dispatches in a single file shows up
    // here as `workers = 1` before any claim is made.
    tracing::trace!(target: "inventory_sched", kind = "workers", workers,
        configured = context.bootstrap.config.account_execution_workers,
        bounded = context.page_slots.is_some());
    let mut summary = if workers == 1 {
        let owned = admission::Owned::default();
        run_worker(
            context,
            sweep,
            budget,
            &slice_exhausted,
            producer_complete,
            seed_duration_ms,
            Worker {
                ledger: &owned,
                all: std::slice::from_ref(&owned),
                concurrency: max_in_flight,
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
            producer_complete,
            seed_duration_ms,
            max_in_flight,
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
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
    worker: Worker<'_>,
) -> Result<SweepSummary, SweepError> {
    let executor = context.bootstrap.executor;
    let owned = worker.ledger;
    let activity = worker.activity;
    let store = context.store;
    let lease_ms = context.lease_ms;
    let delay_ms = u64::try_from(lease_ms / 3)
        .map_err(|_| SweepError::Operation("invalid lease heartbeat interval"))?
        .max(1);
    let heartbeat = Duration::from_millis(delay_ms);
    let work = scheduler::run_with_producer(
        worker.concurrency,
        || may_claim(executor, budget, slice_exhausted),
        || activity.map_or(0, parallel::Activity::work_generation),
        tokio::time::Instant::now,
        |limit| {
            claim(
                context,
                sweep,
                owned,
                worker.all,
                limit,
                budget,
                slice_exhausted,
                producer_complete,
                seed_duration_ms,
            )
        },
        |admitted: Admitted| async move {
            let availability = &std::sync::atomic::AtomicBool::new(false);
            let permit = admitted.permit;
            let lease = admitted.lease;
            let id = admitted.id;
            owned
                .settle(
                    admission::SettleRequest {
                        id,
                        lease,
                        heartbeat,
                        permit,
                        page_slots: context.page_slots.map(|slots| slots.permit_pools()),
                    },
                    || {
                        may_claim(
                            executor,
                            budget,
                            slice_exhausted,
                            producer_complete,
                            seed_duration_ms,
                        )
                    },
                    |lease, keep| page::stage_page(context, lease, keep),
                    |stage, lease| async move {
                        let result = page::commit_stage(context, stage, lease).await;
                        if let Ok(paged) = &result {
                            context.progress.scope(&paged.summary);
                            if paged.work_available {
                                availability.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                        if let Some(activity) = activity
                            && result.as_ref().is_ok_and(|page| page.work_available)
                        {
                            activity.page_committed();
                        }
                        result
                    },
                    |lease| async move {
                        store
                            .renew_lease(&lease, lease_ms)
                            .await
                            .map_err(SweepError::Store)
                    },
                )
                .await
                .map(|summary| {
                    (
                        summary,
                        availability.load(std::sync::atomic::Ordering::Relaxed),
                    )
                })
        },
        |in_flight| owned.set_in_flight(in_flight),
        || producer_complete.load(std::sync::atomic::Ordering::Acquire),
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

fn may_claim(
    executor: &ApiExecutor,
    budget: SliceBudget,
    slice_exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
) -> bool {
    slice_latch::may_claim(
        slice_exhausted,
        || executor.is_cancelled(),
        || {
            producer_complete.load(std::sync::atomic::Ordering::Acquire)
                && now_ms().is_ok_and(|now| {
                    budget.exhausted(now.saturating_sub(
                        seed_duration_ms.load(std::sync::atomic::Ordering::Relaxed),
                    ))
                })
        },
    )
}

async fn claim(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    owned: &admission::Owned,
    all_owned: &[admission::Owned],
    limit: u16,
    budget: SliceBudget,
    slice_exhausted: &std::sync::atomic::AtomicBool,
    producer_complete: &std::sync::atomic::AtomicBool,
    seed_duration_ms: &std::sync::atomic::AtomicI64,
) -> Result<Vec<Admitted>, SweepError> {
    let waiting = std::time::Instant::now();
    let mut reservation =
        super::shared::reserve(context.page_slots, limit, context.bootstrap.executor).await?;
    // The slice may have ended while another worker held the last slot.
    if !may_claim(
        context.bootstrap.executor,
        budget,
        slice_exhausted,
        producer_complete,
        seed_duration_ms,
    ) {
        return Ok(Vec::new());
    }
    let claiming = std::time::Instant::now();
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
    let metrics = &context.bootstrap.metrics;
    metrics.claim_timed(waiting, claiming, leases.is_empty());
    metrics.claimed(leases.len());
    // Names only the claiming thread and counts. Scope keys stay out.
    let thread = std::thread::current();
    tracing::trace!(target: "inventory_sched", kind = "claim",
        thread = thread.name().unwrap_or("main"),
        wanted = reservation.count, got = leases.len(),
        reserve_us = claiming.saturating_duration_since(waiting).as_micros(),
        store_us = claiming.elapsed().as_micros());
    if context.progress.enabled() {
        let (depth, in_flight) = admission::queue_report(
            leases.first().and_then(|lease| lease.pending_work()),
            all_owned.iter().fold(0_usize, |total, owned| {
                total.saturating_add(owned.in_flight())
            }),
            leases.len(),
        );
        context.progress.queue(depth, in_flight);
    }
    if leases.is_empty() {
        return Ok(admitted);
    }
    if leases.len() > usize::from(reservation.count) {
        settle_owned(context.store, leases.into_iter()).await?;
        return Err(SweepError::Operation(
            "store returned more work than reserved",
        ));
    }
    let ids = match owned.admit_batch(&leases) {
        Ok(ids) => ids,
        Err(error) => {
            settle_owned(context.store, leases.into_iter()).await?;
            return Err(error);
        }
    };
    for (id, lease) in ids.zip(leases) {
        admitted.push(Admitted {
            id,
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
    add_resource_writes(summary, other.resource_writes)
}

pub(super) fn add_resource_writes(
    summary: &mut SweepSummary,
    resource_writes: u64,
) -> Result<(), SweepError> {
    summary.resource_writes = summary
        .resource_writes
        .checked_add(resource_writes)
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
