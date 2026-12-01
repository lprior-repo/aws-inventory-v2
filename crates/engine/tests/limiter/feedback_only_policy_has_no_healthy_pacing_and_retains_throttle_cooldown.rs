use std::sync::Arc;

use super::*;

fn feedback_executor(max_attempts: u32) -> Result<ApiExecutor, ApiError> {
    ApiExecutor::with_default_policy(
        ExecutorConfig {
            global_concurrency: 2,
            per_bucket_concurrency: Some(2),
            max_attempts,
            ..config()
        },
        BucketPolicy::FeedbackOnly { concurrency: 2 },
        BTreeMap::new(),
    )
}

#[tokio::test(start_paused = true)]
pub(super) async fn healthy_feedback_only_calls_start_without_pacing() -> TestResult {
    let executor = feedback_executor(3)?;
    let starts = Mutex::new(Vec::new());
    let first = executor.execute("aws", || async { record(&starts) });
    let second = executor.execute("aws", || async { record(&starts) });
    tokio::try_join!(first, second)?;
    let starts = recorded(&starts)?;
    assert!(matches!(starts.as_slice(), [first, second] if first == second));
    Ok(())
}

#[tokio::test(start_paused = true)]
pub(super) async fn generic_default_admits_a_full_bucket_immediately() -> TestResult {
    let executor = ApiExecutor::new(ExecutorConfig {
        global_concurrency: 12,
        ..ExecutorConfig::default()
    })?;
    let start = Instant::now();
    let barrier = Barrier::new(12);
    bounded_barrier_case(
        stream::iter(0..12)
            .map(Ok)
            .try_for_each_concurrent(12, |_| {
                executor.execute("same", || async {
                    barrier.wait().await;
                    Ok(())
                })
            }),
    )
    .await?;
    assert_eq!(start.elapsed(), Duration::ZERO);
    Ok(())
}

#[tokio::test(start_paused = true)]
pub(super) async fn no_hint_throttle_cooldown_is_shared_with_fresh_calls() -> TestResult {
    let executor = feedback_executor(1)?;
    let starts = Arc::new(Mutex::new(Vec::new()));
    let throttled = executor
        .execute("aws", || async {
            record(&starts)?;
            Err::<(), ApiError>(ApiError::Throttled("request limit".into()))
        })
        .await;
    assert!(matches!(throttled, Err(ApiError::Exhausted(_))));
    let fresh_starts = Arc::clone(&starts);
    let fresh = tokio::spawn(async move {
        executor
            .execute("aws", || async { record(&fresh_starts) })
            .await
    });
    tokio::task::yield_now().await;
    assert_eq!(recorded(&starts)?.len(), 1);
    tokio::time::advance(Duration::from_millis(100)).await;
    fresh.await??;
    assert_eq!(recorded(&starts)?.len(), 2);
    Ok(())
}

#[test]
pub(super) fn feedback_only_policy_uses_a_concurrency_only_json_shape() -> TestResult {
    let policy = BucketPolicy::FeedbackOnly { concurrency: 2 };
    let encoded = serde_json::to_string(&policy)?;
    assert_eq!(encoded, r#"{"concurrency":2}"#);
    assert_eq!(serde_json::from_str::<BucketPolicy>(&encoded)?, policy);
    assert!(serde_json::from_str::<BucketPolicy>(r#"{"concurrency":2,"max_rps":1}"#).is_err());
    Ok(())
}
