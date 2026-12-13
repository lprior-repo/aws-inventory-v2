use std::{
    future::Future,
    time::{Duration, Instant},
};

use futures_util::{StreamExt, stream};
use inventory_fleet_core::{
    AccountOutcome, AccountReport, FleetPlan, FleetTotals, Outcome, Result, Shard, Target,
};
use tokio_util::sync::CancellationToken;

use crate::{FleetReport, report::elapsed};

mod deadline;

/// Implementations own all I/O for one account and must cooperate with the
/// supplied cancellation token. No task is detached by the orchestrator.
pub trait AccountRunner: Sync {
    fn run(
        &self,
        target: &Target,
        cancel: CancellationToken,
    ) -> impl Future<Output = std::result::Result<AccountReport, RunFailure>> + Send;

    /// Use a nonblocking execution path when accounts share a polling thread.
    fn run_multiplexed(
        &self,
        target: &Target,
        cancel: CancellationToken,
    ) -> impl Future<Output = std::result::Result<AccountReport, RunFailure>> + Send {
        self.run(target, cancel)
    }

    fn transport_report(&self) -> Option<crate::TransportReport> {
        None
    }

    fn aws_limits_report(&self) -> Vec<inventory_sweep::BucketLimit> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("account execution failed ({code})")]
pub struct RunFailure {
    pub outcome: Outcome,
    pub code: &'static str,
}

impl RunFailure {
    pub fn failed(code: &'static str) -> Self {
        Self {
            outcome: Outcome::Failed,
            code,
        }
    }
}

/// Allocates at most `active_accounts` running futures. Account enumeration is
/// lazy, so a 100k-account plan does not create 100k tasks or credential loads.
pub async fn run(
    plan: &FleetPlan,
    shard: Shard,
    runner: &impl AccountRunner,
    cancel: CancellationToken,
) -> Result<FleetReport> {
    let started = Instant::now();
    let selected = plan.selected_count(shard);
    let budget = plan.budget().spec();
    let mut accounts = Vec::new();
    accounts.try_reserve_exact(selected)?;
    let mut totals = FleetTotals::default();
    let timeout = Duration::from_secs(u64::from(budget.account_timeout_seconds));
    let grace = Duration::from_secs(u64::from(budget.shutdown_grace_seconds));
    let local = cancel.child_token();
    let mut failure = None;
    let jobs = stream::iter(plan.selected(shard))
        .map(|target| execute(target, runner, &local, timeout, grace, true))
        .buffer_unordered(usize::from(budget.active_accounts));
    tokio::pin!(jobs);
    // Only constant-time accounting occurs between polls. Output is emitted by
    // the caller after all child futures have completed or been cancelled.
    while let Some((id, report)) = jobs.next().await {
        let settled = AccountOutcome::new(plan, id, report).and_then(|outcome| {
            totals.record(&outcome)?;
            Ok(outcome)
        });
        let outcome = match settled {
            Ok(outcome) => outcome,
            Err(error) => {
                local.cancel();
                failure.get_or_insert(error);
                continue;
            }
        };
        tracing::info!(account = outcome.report().account, outcome = ?outcome.report().outcome, elapsed_ms = outcome.report().elapsed_ms, "fleet account settled");
        accounts.push(outcome.into_report());
    }
    if let Some(error) = failure {
        return Err(error);
    }
    accounts.sort_unstable_by(|left, right| left.account.cmp(&right.account));
    let mut report =
        FleetReport::from_ordered_accounts(plan, shard, selected, started, totals, accounts);
    report.transport = runner.transport_report();
    report.aws_limits = runner.aws_limits_report();
    report.aws_limits.sort_unstable_by(|left, right| {
        left.bucket
            .cmp(&right.bucket)
            .then_with(|| left.throttles.cmp(&right.throttles))
            .then_with(|| left.requests.cmp(&right.requests))
    });
    Ok(report)
}

pub(crate) async fn execute(
    target: &Target,
    runner: &impl AccountRunner,
    parent: &CancellationToken,
    timeout: Duration,
    grace: Duration,
    multiplexed: bool,
) -> (inventory_fleet_core::TargetId, AccountReport) {
    let started = Instant::now();
    if parent.is_cancelled() {
        return (
            target.id(),
            failed(
                target,
                RunFailure {
                    outcome: Outcome::Cancelled,
                    code: "cancelled_before_start",
                },
                started,
            ),
        );
    }
    let cancel = parent.child_token();
    let deadline = match tokio::time::Instant::now().checked_add(timeout) {
        Some(deadline) => deadline,
        None => {
            return (
                target.id(),
                failed(
                    target,
                    RunFailure::failed("account_deadline_overflow"),
                    started,
                ),
            );
        }
    };
    let observer = deadline::Observer::start(cancel.clone(), deadline);
    let work = async {
        // Drain can poll this future before the select ever polled it.
        if cancel.is_cancelled() {
            return Err(RunFailure {
                outcome: Outcome::Cancelled,
                code: "cancelled_before_start",
            });
        }
        if multiplexed {
            runner.run_multiplexed(target, cancel.clone()).await
        } else {
            runner.run(target, cancel.clone()).await
        }
    };
    tokio::pin!(work);
    // Observe work settlement before joining the independent deadline watcher.
    let (stop_result, work_outcome) = tokio::select! {
        biased;
        () = parent.cancelled() => {
            let stop = observer.stop();
            tokio::join!(stop, drain(&mut work, &cancel, grace, Outcome::Cancelled))
        }
        () = tokio::time::sleep_until(deadline) => {
            let stop = observer.stop();
            tokio::join!(stop, drain(&mut work, &cancel, grace, Outcome::TimedOut))
        }
        result = &mut work => {
            let parent_cancelled = parent.is_cancelled();
            let deadline_passed = tokio::time::Instant::now() >= deadline;
            let stop = observer.stop();
            let classified = observed_result(result, parent_cancelled, deadline_passed);
            (stop.await, classified)
        }
    };
    if let Err(error) = stop_result {
        return (target.id(), failed(target, error, started));
    }
    match work_outcome {
        Ok(mut report) => {
            report.elapsed_ms = elapsed(started);
            (target.id(), report)
        }
        Err(error) => (target.id(), failed(target, error, started)),
    }
}

fn observed_result(
    result: std::result::Result<AccountReport, RunFailure>,
    cancelled: bool,
    expired: bool,
) -> std::result::Result<AccountReport, RunFailure> {
    let expected = match (cancelled, expired) {
        (true, _) => RunFailure {
            outcome: Outcome::Cancelled,
            code: "cancelled",
        },
        (false, true) => RunFailure {
            outcome: Outcome::TimedOut,
            code: "account_deadline",
        },
        (false, false) => return result,
    };
    match result {
        Err(failure) if failure.code == "shutdown_deadline_leases_may_remain" => Err(RunFailure {
            outcome: expected.outcome,
            code: failure.code,
        }),
        Err(failure) if failure.outcome == expected.outcome => Err(failure),
        _ => Err(expected),
    }
}

async fn drain<F>(
    work: F,
    cancel: &CancellationToken,
    grace: Duration,
    outcome: Outcome,
) -> std::result::Result<AccountReport, RunFailure>
where
    F: Future<Output = std::result::Result<AccountReport, RunFailure>>,
{
    cancel.cancel();
    // The result is deliberately not promoted to Complete after the caller's
    // cancellation/deadline. An interrupted fleet remains explicitly partial.
    let code = match tokio::time::timeout(grace, work).await {
        Ok(Err(failure)) if failure.code == "shutdown_deadline_leases_may_remain" => failure.code,
        Ok(_) => match outcome {
            Outcome::TimedOut => "account_deadline",
            _ => "cancelled",
        },
        Err(_) => "shutdown_deadline_leases_may_remain",
    };
    Err(RunFailure { outcome, code })
}

pub(crate) fn failed(target: &Target, error: RunFailure, started: Instant) -> AccountReport {
    AccountReport {
        account: target.account().to_owned(),
        outcome: error.outcome,
        elapsed_ms: elapsed(started),
        counts_complete: false,
        rows: 0,
        resource_writes: 0,
        pages: 0,
        scopes_complete: 0,
        scopes_incomplete: 0,
        incomplete_scopes: None,
        work_remaining: 0,
        api_attempts: 0,
        api_retries: 0,
        api_throttles: 0,
        error_code: Some(error.code.to_owned()),
    }
}
