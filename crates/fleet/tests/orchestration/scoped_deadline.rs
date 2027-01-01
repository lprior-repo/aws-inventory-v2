use super::*;
use std::sync::atomic::AtomicBool;

#[derive(Default)]
struct ScopedAccount {
    entered: tokio::sync::Notify,
    cancellation_observed: AtomicBool,
    joined: AtomicBool,
}

impl AccountRunner for ScopedAccount {
    async fn run(
        &self,
        _: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        let runtime = tokio::runtime::Handle::current();
        self.entered.notify_one();
        let cancelled = tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        runtime.block_on(async {
                            tokio::time::timeout(Duration::from_secs(5), cancel.cancelled())
                                .await
                                .is_ok()
                        })
                    })
                    .join()
                    .map_err(|_| RunFailure::failed("fixture_worker_panicked"))
            })
        })?;
        self.cancellation_observed
            .store(cancelled, Ordering::Release);
        self.joined.store(true, Ordering::Release);
        Err(RunFailure {
            outcome: Outcome::Cancelled,
            code: "fixture_cancelled",
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn account_deadline_observer_remains_live_during_a_scoped_join()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let runner = ScopedAccount::default();
    let report =
        inventory_fleet::run_parallel(&plan, Shard::default(), &runner, CancellationToken::new())
            .await?;
    assert_eq!(report.totals.accounts_timed_out, 1);
    assert!(runner.cancellation_observed.load(Ordering::Acquire));
    assert!(runner.joined.load(Ordering::Acquire));
    assert!(!report.complete);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn caller_cancellation_remains_distinct_during_a_scoped_join()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let runner = std::sync::Arc::new(ScopedAccount::default());
    let parent = CancellationToken::new();
    let signal = parent.clone();
    let watched = std::sync::Arc::clone(&runner);
    let observer = tokio::spawn(async move {
        watched.entered.notified().await;
        signal.cancel();
    });
    let result =
        inventory_fleet::run_parallel(&plan, Shard::default(), runner.as_ref(), parent).await;
    observer.await?;
    let report = result?;
    assert_eq!(report.totals.accounts_cancelled, 1);
    assert_eq!(report.totals.accounts_timed_out, 0);
    assert!(runner.cancellation_observed.load(Ordering::Acquire));
    assert!(runner.joined.load(Ordering::Acquire));
    Ok(())
}

struct CancelParentDuringDrain(CancellationToken);

impl AccountRunner for CancelParentDuringDrain {
    async fn run(
        &self,
        _: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        cancel.cancelled().await;
        self.0.cancel();
        Err(RunFailure {
            outcome: Outcome::Cancelled,
            code: "fixture_drained",
        })
    }
}

#[tokio::test(start_paused = true)]
async fn selected_deadline_keeps_its_cause_when_parent_cancels_during_drain()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = plan(1, 1, 1)?;
    let parent = CancellationToken::new();
    let runner = CancelParentDuringDrain(parent.clone());
    let report = inventory_fleet::run(&plan, Shard::default(), &runner, parent).await?;
    assert_eq!(report.totals.accounts_timed_out, 1);
    assert_eq!(report.totals.accounts_cancelled, 0);
    Ok(())
}
