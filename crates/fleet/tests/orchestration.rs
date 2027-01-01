#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_fleet::{
    AccountRunner, RunFailure,
    core::{AccountReport, FleetPlan, Outcome, Shard, Target},
};

#[path = "orchestration/scoped_deadline.rs"]
mod scoped_deadline;
use std::{
    collections::BTreeSet,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio_util::sync::CancellationToken;

fn plan(
    accounts: usize,
    active: u16,
    workers: u16,
) -> Result<FleetPlan, Box<dyn std::error::Error>> {
    let targets = (0..accounts)
        .map(|id| format!(r#"{{ account = "{id:012}", home_region = "us-east-1" }}"#))
        .collect::<Vec<_>>()
        .join(", ");
    let input = format!(
        r#"version = 1
targets = [{targets}]
[budget]
active_accounts = {active}
execution_workers = {workers}
account_timeout_seconds = 1
shutdown_grace_seconds = 1"#
    );
    Ok(FleetPlan::from_toml(input.as_bytes(), &HOST)?)
}

fn success(target: &Target) -> AccountReport {
    AccountReport {
        account: target.account().to_owned(),
        outcome: Outcome::Complete,
        elapsed_ms: 0,
        counts_complete: true,
        rows: 1,
        resource_writes: 1,
        pages: 1,
        scopes_complete: 1,
        scopes_incomplete: 0,
        incomplete_scopes: None,
        work_remaining: 0,
        api_attempts: 1,
        api_retries: 0,
        api_throttles: 0,
        error_code: None,
    }
}

#[derive(Default)]
struct Recorder {
    active: AtomicUsize,
    peak: AtomicUsize,
    started: AtomicUsize,
    threads: Mutex<BTreeSet<String>>,
    stall: bool,
}

struct Active<'a>(&'a AtomicUsize);
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl AccountRunner for Recorder {
    async fn run(
        &self,
        target: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        self.started.fetch_add(1, Ordering::SeqCst);
        let active = self.active.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        self.peak.fetch_max(active, Ordering::SeqCst);
        let _guard = Active(&self.active);
        self.threads
            .lock()
            .map_err(|_| RunFailure::failed("test_mutex"))?
            .insert(format!("{:?}", std::thread::current().id()));
        if self.stall {
            cancel.cancelled().await;
            Err(RunFailure {
                outcome: Outcome::Cancelled,
                code: "test_cancelled",
            })
        } else {
            tokio::time::sleep(Duration::from_millis(1)).await;
            Ok(success(target))
        }
    }
}

#[tokio::test]
async fn account_admission_is_bounded_and_each_target_completes_once()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1000, 7, 4)?;
    let runner = Recorder::default();
    let report =
        inventory_fleet::run(&plan, Shard::default(), &runner, CancellationToken::new()).await?;
    assert!(report.complete);
    assert_eq!(report.totals.accounts_complete, 1000);
    assert_eq!(runner.started.load(Ordering::SeqCst), 1000);
    assert!(runner.peak.load(Ordering::SeqCst) <= 7);
    assert_eq!(runner.active.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn deadline_cancels_and_drains_every_account() -> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(20, 7, 4)?;
    let runner = Recorder {
        stall: true,
        ..Default::default()
    };
    let report =
        inventory_fleet::run(&plan, Shard::default(), &runner, CancellationToken::new()).await?;
    assert!(!report.complete);
    assert_eq!(report.totals.accounts_timed_out, 20);
    assert!(report.accounts.iter().all(|account| {
        account.outcome == Outcome::TimedOut
            && account.error_code.as_deref() == Some("account_deadline")
    }));
    assert_eq!(runner.active.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn parent_cancellation_and_expired_deadline_ready_before_repoll_reports_cancelled()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let runner = Recorder {
        stall: true,
        ..Default::default()
    };
    let cancel = CancellationToken::new();
    let run = inventory_fleet::run(&plan, Shard::default(), &runner, cancel.clone());
    tokio::pin!(run);

    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(runner.started.load(Ordering::SeqCst), 1);
    tokio::time::advance(Duration::from_secs(2)).await;
    cancel.cancel();
    let report = run.await?;

    assert!(!report.complete);
    assert_eq!(report.totals.accounts_cancelled, 1);
    assert_eq!(report.totals.accounts_timed_out, 0);
    let account = report.accounts.first();
    assert_eq!(account.map(|a| a.outcome), Some(Outcome::Cancelled));
    assert_eq!(
        account.and_then(|a| a.error_code.as_deref()),
        Some("cancelled")
    );
    assert_eq!(runner.active.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn a_cancelled_fleet_never_starts_credentials_or_collection()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(10_000, 32, 8)?;
    let runner = Recorder::default();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let report = inventory_fleet::run(&plan, Shard::default(), &runner, cancel).await?;
    assert_eq!(report.totals.accounts_cancelled, 10_000);
    assert_eq!(runner.started.load(Ordering::SeqCst), 0);
    assert!(!report.complete);
    Ok(())
}

struct Immediate<'a>(&'a AtomicUsize);

struct NeverCompletes<'a>(&'a AtomicUsize);

impl AccountRunner for NeverCompletes<'_> {
    async fn run(&self, _: &Target, _: CancellationToken) -> Result<AccountReport, RunFailure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn drain_grace_expiry_reports_that_leases_may_remain()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let started = AtomicUsize::new(0);
    let runner = NeverCompletes(&started);
    let run = inventory_fleet::run(&plan, Shard::default(), &runner, CancellationToken::new());
    tokio::pin!(run);

    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(started.load(Ordering::SeqCst), 1);
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    assert!(futures_util::poll!(&mut run).is_pending());
    tokio::time::advance(Duration::from_secs(1)).await;
    let report = run.await?;

    assert!(!report.complete);
    assert_eq!(report.totals.accounts_timed_out, 1);
    let account = report.accounts.first();
    assert_eq!(
        account.map(|item_account| item_account.outcome),
        Some(Outcome::TimedOut)
    );
    assert_eq!(
        account.and_then(|item_account| item_account.error_code.as_deref()),
        Some("shutdown_deadline_leases_may_remain")
    );
    Ok(())
}

struct ProgressThenWait<'a>(&'a AtomicUsize);

impl AccountRunner for ProgressThenWait<'_> {
    async fn run(
        &self,
        _: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        tokio::time::sleep(Duration::from_millis(750)).await;
        self.0.store(1, Ordering::SeqCst);
        cancel.cancelled().await;
        Err(RunFailure {
            outcome: Outcome::Cancelled,
            code: "runner_cancelled",
        })
    }
}

#[tokio::test(start_paused = true)]
async fn runner_progress_does_not_reset_the_absolute_account_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let progressed = AtomicUsize::new(0);
    let runner = ProgressThenWait(&progressed);
    let run = inventory_fleet::run(&plan, Shard::default(), &runner, CancellationToken::new());
    tokio::pin!(run);

    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(progressed.load(Ordering::SeqCst), 0);
    tokio::time::advance(Duration::from_millis(750)).await;
    tokio::task::yield_now().await;
    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(progressed.load(Ordering::SeqCst), 1);
    tokio::time::advance(Duration::from_millis(250)).await;
    let report = tokio::time::timeout(Duration::from_millis(10), &mut run).await??;

    assert!(!report.complete);
    assert_eq!(report.totals.accounts_timed_out, 1);
    assert_eq!(
        report
            .accounts
            .first()
            .and_then(|account| account.error_code.as_deref()),
        Some("account_deadline")
    );
    Ok(())
}

impl AccountRunner for Immediate<'_> {
    async fn run(
        &self,
        target: &Target,
        _cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(success(target))
    }
}

#[tokio::test(start_paused = true)]
async fn caller_cancellation_during_observer_join_preserves_settled_account()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let settled = AtomicUsize::new(0);
    let runner = Immediate(&settled);
    let cancel = CancellationToken::new();
    let run = inventory_fleet::run(&plan, Shard::default(), &runner, cancel.clone());
    tokio::pin!(run);

    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(settled.load(Ordering::Relaxed), 1);
    cancel.cancel();
    let report = run.await?;

    assert!(report.complete);
    assert_eq!(report.totals.accounts_complete, 1);
    assert_eq!(report.totals.accounts_cancelled, 0);
    assert_eq!(report.totals.resource_writes, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn work_completing_before_deadline_is_not_misclassified_as_timed_out()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let settled = AtomicUsize::new(0);
    let runner = Immediate(&settled);
    let run = inventory_fleet::run(&plan, Shard::default(), &runner, CancellationToken::new());
    tokio::pin!(run);

    assert!(futures_util::poll!(&mut run).is_pending());
    assert_eq!(settled.load(Ordering::Relaxed), 1);
    tokio::time::advance(Duration::from_secs(5)).await;
    let report = run.await?;

    assert!(report.complete);
    assert_eq!(report.totals.accounts_complete, 1);
    assert_eq!(report.totals.accounts_timed_out, 0);
    Ok(())
}

struct CancelWhileCompleting(CancellationToken);

impl AccountRunner for CancelWhileCompleting {
    async fn run(
        &self,
        target: &Target,
        _: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        self.0.cancel();
        Ok(success(target))
    }
}

#[tokio::test(start_paused = true)]
async fn caller_cancellation_in_the_completion_poll_does_not_report_success()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let cancel = CancellationToken::new();
    let runner = CancelWhileCompleting(cancel.clone());
    let report = inventory_fleet::run(&plan, Shard::default(), &runner, cancel).await?;

    assert!(!report.complete);
    assert_eq!(report.totals.accounts_complete, 0);
    assert_eq!(report.totals.accounts_cancelled, 1);
    assert_eq!(
        report
            .accounts
            .first()
            .and_then(|account| account.error_code.as_deref()),
        Some("cancelled")
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scoped_workers_share_a_queue_and_use_multiple_cpu_threads()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1000, 13, 4)?;
    let runner = Recorder::default();
    let report =
        inventory_fleet::run_parallel(&plan, Shard::new(1, 3)?, &runner, CancellationToken::new())
            .await?;
    assert!(report.complete);
    assert_eq!(report.selected_accounts, 333);
    assert_eq!(report.totals.accounts_complete, 333);
    assert_eq!(report.plan_fingerprint, plan.fingerprint_hex());
    assert!(report.accounts.iter().map(|row| &row.account).is_sorted());
    assert_eq!(report.accounts.len(), 333);
    assert_eq!(runner.started.load(Ordering::SeqCst), 333);
    assert!(runner.peak.load(Ordering::SeqCst) <= 13);
    assert_eq!(runner.active.load(Ordering::SeqCst), 0);
    assert!(runner.threads.lock().map_err(|_| "poisoned")?.len() > 1);
    Ok(())
}

#[tokio::test]
async fn parallel_entry_rejects_current_thread_runtime_without_panicking()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let result = inventory_fleet::run_parallel(
        &plan,
        Shard::default(),
        &Recorder::default(),
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        result,
        Err(inventory_fleet::ParallelError::Runtime)
    ));
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancellation_from_an_owned_sibling_task_unblocks_scoped_workers()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(100, 8, 4)?;
    let runner = Recorder {
        stall: true,
        ..Default::default()
    };
    let cancel = CancellationToken::new();
    let sibling = cancel.clone();
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(async move {
        tokio::time::sleep(Duration::from_millis(20)).await;
        sibling.cancel();
    });
    let report = inventory_fleet::run_parallel(&plan, Shard::default(), &runner, cancel).await?;
    while let Some(result) = tasks.join_next().await {
        result?;
    }
    assert_eq!(report.totals.accounts_cancelled, 100);
    assert!(runner.started.load(Ordering::SeqCst) <= 8);
    assert_eq!(runner.active.load(Ordering::SeqCst), 0);
    Ok(())
}

const HOST: inventory_fleet::core::Host = inventory_fleet::core::Host {
    memory: inventory_fleet::core::HostMemory {
        bytes: inventory_fleet::core::FALLBACK_PAGE_MEMORY,
        source: inventory_fleet::core::MemorySource::Fallback,
    },
    parallelism: inventory_fleet::core::Parallelism::Unavailable,
};
