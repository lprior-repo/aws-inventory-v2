use std::{collections::HashSet, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use futures_util::{StreamExt, stream};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::{
    aws::Aws,
    ledger::{Ledger, RecoveryProbe, Stage},
    limits::{CallError, pause_until},
    model::{Kind, Manifest},
    service::{DeleteOutcome, Quotas, Service},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Apply,
    Destroy,
}

impl Action {
    const fn acknowledged(self) -> Stage {
        match self {
            Self::Apply => Stage::ApplyAcknowledged,
            Self::Destroy => Stage::DeleteAcknowledged,
        }
    }

    const fn verified(self) -> Stage {
        match self {
            Self::Apply => Stage::Present,
            Self::Destroy => Stage::Absent,
        }
    }
}

struct Run<'a> {
    aws: &'a Aws,
    plan: &'a Manifest,
    stop: &'a CancellationToken,
    action: Action,
    parallelism: usize,
    quotas: &'a Quotas,
    ledger: &'a Ledger,
}

pub(crate) async fn run(
    aws: &Aws,
    plan: &Manifest,
    stop: &CancellationToken,
    action: Action,
    parallelism: usize,
    quotas: &Quotas,
    ledger: &Ledger,
) -> Result<()> {
    let started = Instant::now();
    ensure!(
        action != Action::Apply || !ledger.has_pending_delete(),
        "finish the interrupted destroy before applying the fixture again"
    );
    if ledger.has_ambiguous_create() {
        // An interrupted request can still be settling on AWS after the process dies.
        eprintln!("waiting 60 seconds before reconciling interrupted creates");
        let settle = started
            .checked_add(Duration::from_secs(60))
            .context("recovery deadline is out of range")?;
        pause_until(stop, settle).await?;
    }
    let run = &Run {
        aws,
        plan,
        stop,
        action,
        parallelism,
        quotas,
        ledger,
    };
    let failures = stream::iter(Kind::ALL.into_iter().filter(|&kind| plan.count(kind) != 0))
        .map(|kind| async move {
            let result = run_kind(run, kind).await;
            (kind, result)
        })
        .buffer_unordered(Kind::ALL.len())
        .fold(0usize, |failures, (kind, result)| async move {
            if let Err(error) = result {
                if action == Action::Apply {
                    stop.cancel();
                }
                eprintln!("{kind}: {error:#}");
                failures.saturating_add(1)
            } else {
                failures
            }
        })
        .await;
    ensure!(
        failures == 0 && !stop.is_cancelled(),
        "fixture did not converge; keep the manifest and SQLite ledger and rerun apply or destroy"
    );
    let elapsed = started.elapsed().as_secs_f64();
    match action {
        Action::Apply => println!(
            "{}: {} fixture resources visible ({elapsed:.2}s)",
            plan.id,
            plan.total()
        ),
        Action::Destroy => println!(
            "{}: no fixture resources remain visible ({elapsed:.2}s)",
            plan.id
        ),
    }
    Ok(())
}

async fn run_kind(run: &Run<'_>, kind: Kind) -> Result<()> {
    let service = Service::new(kind, run.aws, run.plan, run.stop, run.quotas)?;
    let expected: HashSet<_> = run.plan.resources(kind).collect();
    let initial = service
        .inventory()
        .await
        .context("reading initial inventory")?;
    if run.action == Action::Apply {
        ensure!(
            initial.is_subset(&expected),
            "unexpected names in the fixture namespace; refusing to apply ({})",
            differences(&expected, &initial)
        );
    }
    let needs_work = |name: &&String| {
        run.action == Action::Apply
            || initial.contains(*name)
            || run.ledger.recovery_probe(name) != RecoveryProbe::Untouched
    };
    let target_count = expected.iter().filter(needs_work).count();
    let summary = submit(
        run,
        &service,
        expected.iter().filter(needs_work),
        &initial,
        kind,
    )
    .await;
    let unfinished = target_count
        .saturating_sub(summary.completed)
        .saturating_sub(summary.failed)
        .saturating_sub(summary.unresolved);
    ensure!(
        summary.failed == 0 && unfinished == 0 && !run.stop.is_cancelled(),
        "{} completed, {} failed, {} unresolved, {unfinished} not completed",
        summary.completed,
        summary.failed,
        summary.unresolved
    );
    let empty = HashSet::new();
    let target = match run.action {
        Action::Apply => &expected,
        Action::Destroy => &empty,
    };
    verify(
        &service,
        run.stop,
        target,
        run.action == Action::Destroy && initial.is_empty() && target_count == 0,
    )
    .await?;
    run.ledger.settle(kind, run.action.verified()).await?;
    ensure!(
        summary.unresolved == 0,
        "{} resource(s) remain unresolved from an unacknowledged create; rerun destroy to probe again",
        summary.unresolved
    );
    Ok(())
}

#[derive(Default)]
struct Summary {
    completed: usize,
    failed: usize,
    unresolved: usize,
}

async fn submit<'a>(
    run: &Run<'_>,
    service: &Service<'_>,
    names: impl Iterator<Item = &'a String>,
    initial: &HashSet<String>,
    kind: Kind,
) -> Summary {
    stream::iter(names)
        .take_while(|_| futures_util::future::ready(!run.stop.is_cancelled()))
        .map(|name| async move {
            let result = reconcile(run, service, name, initial.contains(name)).await;
            (name, result)
        })
        .buffer_unordered(run.parallelism)
        .fold(
            Summary::default(),
            |mut summary, (name, result)| async move {
                match result {
                    Ok(ReconcileOutcome::Completed) => {
                        summary.completed = summary.completed.saturating_add(1);
                        if summary.completed.is_multiple_of(250) {
                            eprintln!("{kind}: {} resources processed", summary.completed);
                        }
                    }
                    Ok(ReconcileOutcome::Unresolved) => {
                        summary.unresolved = summary.unresolved.saturating_add(1);
                        eprintln!("{name}: unacknowledged create remains unresolved");
                    }
                    Err(error)
                        if matches!(
                            error.downcast_ref::<CallError>(),
                            Some(CallError::Stopped)
                        ) => {}
                    Err(error) => {
                        if summary.failed < 12 {
                            eprintln!("{name}: {error:#}");
                        }
                        summary.failed = summary.failed.saturating_add(1);
                        if run.action == Action::Apply {
                            run.stop.cancel();
                        }
                    }
                }
                summary
            },
        )
        .await
}

enum ReconcileOutcome {
    Completed,
    Unresolved,
}

async fn reconcile(
    run: &Run<'_>,
    service: &Service<'_>,
    name: &str,
    listed: bool,
) -> Result<ReconcileOutcome> {
    let action = run.action;
    let recovery = run.ledger.recovery_probe(name);
    let may_be_propagating = listed
        || matches!(
            recovery,
            RecoveryProbe::UnacknowledgedCreate | RecoveryProbe::SettlingCreate
        );
    match action {
        Action::Apply => {
            run.ledger.record(name, Stage::Applying).await?;
            service
                .apply(
                    name,
                    may_be_propagating,
                    recovery != RecoveryProbe::Untouched,
                )
                .await?
        }
        Action::Destroy => {
            let outcome = service
                .destroy(name, may_be_propagating, async || {
                    run.ledger.record(name, Stage::Deleting).await
                })
                .await?;
            if matches!(outcome, DeleteOutcome::InitialNotFound) {
                if recovery == RecoveryProbe::UnacknowledgedCreate {
                    return Ok(ReconcileOutcome::Unresolved);
                }
                return Ok(ReconcileOutcome::Completed);
            }
        }
    }
    run.ledger
        .record(name, action.acknowledged())
        .await
        .map(|()| ReconcileOutcome::Completed)
}

async fn verify(
    service: &Service<'_>,
    stop: &CancellationToken,
    expected: &HashSet<String>,
    pause_first: bool,
) -> Result<()> {
    let started = Instant::now();
    let deadline = started
        .checked_add(Duration::from_secs(300))
        .context("inventory deadline is out of range")?;
    let interval = Duration::from_secs(3);
    let mut next = if pause_first {
        started
            .checked_add(interval)
            .context("inventory poll deadline is out of range")?
    } else {
        started
    };
    for _ in 0..=100 {
        pause_until(stop, next).await?;
        let actual = tokio::time::timeout_at(deadline, service.inventory())
            .await
            .context("timed out verifying service inventory")??;
        if &actual == expected {
            return Ok(());
        }
        next = Instant::now()
            .checked_add(interval)
            .context("inventory poll deadline is out of range")?;
        if next >= deadline {
            bail!(
                "service inventory did not converge ({})",
                differences(expected, &actual)
            );
        }
    }
    bail!("service inventory exceeded its verification attempts")
}

fn differences(expected: &HashSet<String>, actual: &HashSet<String>) -> String {
    let extras = actual.difference(expected);
    let sample = extras
        .clone()
        .take(5)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "missing={}, extra={}, sample extra=[{sample}]",
        expected.difference(actual).count(),
        extras.count()
    )
}
