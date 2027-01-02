use inventory_control::{
    Claim, ClaimProgress, ControlStore, Error, JobState, Lease, Report, Result,
};
use inventory_fleet_core::{FleetPlan, Shard};
use serde::Serialize;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::{ServiceContext, ServiceSummary, monitor};
use crate::PgRunner;

#[derive(Serialize)]
struct JobReport<'a> {
    version: u16,
    job_id: &'a inventory_control::Id,
    attempt: u8,
    fleet: &'a crate::FleetReport,
    transport_cumulative_before: crate::TransportReport,
    transport_cumulative_after: crate::TransportReport,
    credential_refresh_cumulative: crate::CredentialRefreshStats,
    writer_cumulative_before: Option<inventory_writer::WriterStats>,
    writer_cumulative_after: Option<inventory_writer::WriterStats>,
}

pub(super) async fn jobs(
    plan: &FleetPlan,
    shard: Shard,
    runner: &PgRunner<'_, '_>,
    context: &ServiceContext<'_>,
) -> Result<ServiceSummary> {
    let ServiceContext {
        store,
        lease,
        signals,
        abort,
    } = context;
    let mut summary = ServiceSummary::default();
    loop {
        if abort.is_cancelled() || signals.draining.is_cancelled() {
            return Ok(summary);
        }
        let claim = match monitor::bounded(store, store.claim_progress(lease)).await {
            Ok(value) => value,
            Err(Error::Draining) => return Ok(summary),
            Err(error) => return Err(error),
        };
        let inner_claim = match claim {
            ClaimProgress::Claimed(claimed_claim) => claimed_claim,
            ClaimProgress::Retired => continue,
            ClaimProgress::Idle => {
                tokio::select! {
                    biased;
                    ()=abort.cancelled()=>return Ok(summary),
                    ()=signals.draining.cancelled()=>return Ok(summary),
                    ()=signals.wake.notified()=>{},
                    ()=tokio::time::sleep(store.options().queue_poll_interval())=>{},
                }
                continue;
            }
        };
        let state = execute((plan, shard), runner, (store, lease), &inner_claim, abort).await?;
        summary.jobs_finished = increment(summary.jobs_finished)?;
        let counter = match state {
            JobState::Complete => &mut summary.jobs_complete,
            JobState::Partial => &mut summary.jobs_partial,
            JobState::Cancelled => &mut summary.jobs_cancelled,
            JobState::Failed => &mut summary.jobs_failed,
            JobState::Queued | JobState::Running => return Err(Error::Protocol("unfinished job")),
        };
        *counter = increment(*counter)?;
    }
}

async fn execute(
    (plan, shard): (&FleetPlan, Shard),
    runner: &PgRunner<'_, '_>,
    (store, lease): (&ControlStore, &Lease),
    claim: &Claim,
    abort: &CancellationToken,
) -> Result<JobState> {
    let cancel = CancellationToken::new();
    let done = CancellationToken::new();
    let mut tasks = JoinSet::new();
    tasks.spawn(monitor::guarded(
        abort.clone(),
        cancel.clone(),
        monitor::job(
            store.clone(),
            claim.clone(),
            done.clone(),
            abort.clone(),
            cancel.clone(),
        ),
    ));
    let transport_before = runner.transport();
    let writer_before = runner.writer_statistics();
    let result = crate::run_parallel(plan, shard, runner, cancel.clone()).await;
    let cancelled = cancel.is_cancelled();
    let flushed = runner.flush_writer().await;
    done.cancel();
    monitor::join_all(&mut tasks).await?;
    if let Err(error) = flushed {
        tracing::error!(%error, "warm writer barrier failed");
        abort.cancel();
        return Err(Error::Protocol("database writer barrier failed"));
    }
    let (state, code, report) = report_result(
        store,
        claim,
        ExecutionOutput {
            runner,
            result,
            cancelled,
            transport_before,
            writer_before,
        },
    );
    Ok(monitor::bounded(
        store,
        store.finish(lease, claim, state, code, report.as_ref()),
    )
    .await?
    .state)
}

struct ExecutionOutput<'a, 'runner, 'catalog> {
    runner: &'a PgRunner<'runner, 'catalog>,
    result: std::result::Result<crate::FleetReport, crate::ParallelError>,
    cancelled: bool,
    transport_before: crate::TransportReport,
    writer_before: Option<inventory_writer::WriterStats>,
}

fn report_result(
    store: &ControlStore,
    claim: &Claim,
    output: ExecutionOutput<'_, '_, '_>,
) -> (JobState, Option<&'static str>, Option<Report>) {
    let ExecutionOutput {
        runner,
        result,
        cancelled,
        transport_before,
        writer_before,
    } = output;
    match result {
        Ok(mut fleet) => {
            let state = successful_state(fleet.complete, cancelled);
            fleet.transport = None;
            fleet.quota = Some(runner.quota_statistics());
            encode_report(
                store,
                state,
                &JobReport {
                    version: 1,
                    job_id: &claim.job.id,
                    attempt: claim.job.attempt,
                    fleet: &fleet,
                    transport_cumulative_before: transport_before,
                    transport_cumulative_after: runner.transport(),
                    credential_refresh_cumulative: runner.credential_refresh_statistics(),
                    writer_cumulative_before: writer_before,
                    writer_cumulative_after: runner.writer_statistics(),
                },
            )
        }
        Err(error) => {
            tracing::warn!(%error,"warm fleet execution failed");
            (JobState::Failed, Some("fleet_execution"), None)
        }
    }
}

fn encode_report(
    store: &ControlStore,
    state: JobState,
    job_report: &JobReport<'_>,
) -> (JobState, Option<&'static str>, Option<Report>) {
    let report = Report::encode(job_report, store.options().spec().report_bytes);
    match report {
        Ok(resolved_report) => (state, None, Some(resolved_report)),
        Err(error) => {
            tracing::warn!(code = error.code(), "fleet report encoding failed");
            (JobState::Failed, Some("report_encoding"), None)
        }
    }
}

fn successful_state(complete: bool, cancelled: bool) -> JobState {
    if cancelled {
        JobState::Cancelled
    } else if complete {
        JobState::Complete
    } else {
        JobState::Partial
    }
}

fn increment(value: u64) -> Result<u64> {
    value
        .checked_add(1)
        .ok_or(Error::Invalid("service counter overflow"))
}

#[cfg(test)]
mod tests {
    use super::successful_state;
    use inventory_control::JobState;

    #[test]
    fn a_cancellation_after_execution_return_does_not_reclassify_success() {
        assert_eq!(successful_state(true, false), JobState::Complete);
        assert_eq!(successful_state(false, false), JobState::Partial);
        assert_eq!(successful_state(true, true), JobState::Cancelled);
    }
}
