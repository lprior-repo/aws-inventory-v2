use std::{error::Error, time::Duration};

use inventory_engine::limiter::{
    ApiError, ExecutorConfig, ExecutorQuotaState, QuotaBudget, RetryAfter, RetryKind,
};
use tokio::time::Instant;

type TestResult = Result<(), Box<dyn Error>>;

fn config() -> ExecutorConfig {
    ExecutorConfig {
        max_attempts: 1,
        attempt_timeout_ms: 5_000,
        max_backoff_ms: 1,
    }
}

#[tokio::test]
async fn retained_executor_reuses_cooldown_and_refuses_overlapping_jobs() -> TestResult {
    let quota = ExecutorQuotaState::new(config(), QuotaBudget::new(8)?)?;
    let first = quota.begin_job()?;
    let start = Instant::now();
    let result = first
        .execute("bucket", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "wait".into(),
                retry_after: RetryAfter::Delay(Duration::from_millis(20)),
            })
        })
        .await;
    assert!(matches!(result, Err(ApiError::Exhausted(_))));
    assert!(matches!(quota.begin_job(), Err(ApiError::Exhausted(_))));
    drop(first);

    let second = quota.begin_job()?;
    second.execute("bucket", || async { Ok(()) }).await?;
    assert!(Instant::now().duration_since(start) >= Duration::from_millis(20));
    assert_eq!(second.stats().attempts, 1);
    Ok(())
}

#[tokio::test]
async fn retained_budget_rejects_new_bucket_without_dispatch() -> TestResult {
    let quota = ExecutorQuotaState::new(config(), QuotaBudget::new(1)?)?;
    let executor = quota.begin_job()?;
    executor.execute("first", || async { Ok(()) }).await?;
    let result = executor.execute("second", || async { Ok(()) }).await;
    assert!(matches!(result, Err(ApiError::Exhausted(_))));
    assert_eq!(executor.stats().attempts, 1);
    Ok(())
}
