use super::super::RunFailure;
use super::Observer;
use inventory_fleet_core::Outcome;
use std::time::Duration;
use tokio::time::{Instant, advance, timeout};
use tokio_util::sync::CancellationToken;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LIMIT: Duration = Duration::from_secs(1);

fn run_case(case: impl std::future::Future<Output = TestResult>) -> TestResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()?
        .block_on(case)
}

#[test]
fn deadline_at_now_cancels_immediately() -> TestResult {
    run_case(async {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Instant::now());
        timeout(Duration::from_millis(10), cancel.cancelled()).await?;
        timeout(LIMIT, observer.stop()).await??;
        assert!(cancel.is_cancelled());
        Ok(())
    })
}

#[test]
fn stop_before_deadline_leaves_cancel_untouched() -> TestResult {
    run_case(async {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Instant::now() + Duration::from_secs(3));
        advance(LIMIT).await;
        timeout(LIMIT, observer.stop()).await??;
        advance(Duration::from_secs(3)).await;
        assert!(!cancel.is_cancelled());
        Ok(())
    })
}

#[test]
fn stop_after_deadline_fires_joins_ok_and_cancels() -> TestResult {
    run_case(async {
        let cancel = CancellationToken::new();
        let deadline = Instant::now() + Duration::from_secs(2);
        let observer = Observer::start(cancel.clone(), deadline);
        assert!(timeout(LIMIT, cancel.cancelled()).await.is_err());
        timeout(Duration::from_secs(2), cancel.cancelled()).await?;
        assert!(Instant::now() >= deadline);
        timeout(LIMIT, observer.stop()).await??;
        assert!(cancel.is_cancelled());
        Ok(())
    })
}

#[test]
fn aborted_observer_reports_join_failure_without_cancelling_account() -> TestResult {
    run_case(async {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Instant::now() + Duration::from_secs(3));
        observer.task.abort();
        let result = timeout(LIMIT, observer.stop()).await?;
        assert!(matches!(
            result,
            Err(RunFailure {
                outcome: Outcome::Failed,
                code: "account_deadline_observer_cancelled"
            })
        ));
        assert!(!cancel.is_cancelled());
        Ok(())
    })
}
