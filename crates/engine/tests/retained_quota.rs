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
    assert!(matches!(
        result,
        Err(ApiError::RetryExhausted { kind: RetryKind::Transient, message })
            if message.contains("wait") && message.contains("server retry directive")
    ));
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

#[tokio::test(start_paused = true)]
async fn rejected_retry_after_releases_retained_quota_after_job_idle_expiry() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = ExecutorQuotaState::new(config(), budget.clone())?;
    let second = ExecutorQuotaState::new(config(), budget.clone())?;
    let executor = first.begin_job()?;
    let rejected = executor
        .execute("old", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Throttled,
                message: "malformed retry hint".into(),
                retry_after: RetryAfter::Invalid,
            })
        })
        .await;
    assert!(matches!(
        rejected,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Throttled,
            ..
        })
    ));
    executor.execute("old", || async { Ok(()) }).await?;
    assert!(matches!(
        executor.execute("new", || async { Ok(()) }).await,
        Err(ApiError::Exhausted(_))
    ));
    drop(executor);
    assert_eq!(budget.retained_entries(), 1);

    tokio::time::advance(Duration::from_secs(301)).await;
    let resolved_executor = second.begin_job()?;
    resolved_executor
        .execute("new", || async { Ok(()) })
        .await?;
    assert_eq!(budget.retained_entries(), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn valid_retry_after_retains_quota_until_its_cooldown_expires() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = ExecutorQuotaState::new(config(), budget.clone())?;
    let second = ExecutorQuotaState::new(config(), budget.clone())?;
    let executor = first.begin_job()?;
    let result = executor
        .execute("old", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "valid retry hint".into(),
                retry_after: RetryAfter::Delay(Duration::from_secs(300)),
            })
        })
        .await;
    assert!(matches!(
        result,
        Err(ApiError::RetryExhausted { kind: RetryKind::Transient, message })
            if message.contains("valid retry hint") && message.contains("server retry directive")
    ));
    drop(executor);

    tokio::time::advance(Duration::from_secs(299)).await;
    let resolved_executor = second.begin_job()?;
    assert!(matches!(
        resolved_executor.execute("new", || async { Ok(()) }).await,
        Err(ApiError::Exhausted(_))
    ));
    tokio::time::advance(Duration::from_secs(1)).await;
    resolved_executor
        .execute("new", || async { Ok(()) })
        .await?;
    assert_eq!(budget.retained_entries(), 1);
    Ok(())
}
