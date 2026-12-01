use super::*;
use futures_util::TryStreamExt;
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::time::{Instant, sleep};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const KEY: &str = "123456789012/us-east-1/ec2";

fn config() -> SweepConfig {
    SweepConfig {
        region: None,
        max_pages: 100,
        concurrency: 32,
        account_execution_workers: 1,
        resume: false,
        endpoint: None,
        ca_bundle: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_rps: Some(100),
        max_rps_milli: None,
        initial_rps: None,
        per_bucket_concurrency: None,
        max_page_size: None,
    }
}

async fn executor(config: &SweepConfig) -> Result<ApiExecutor, SweepError> {
    let credentials = crate::credentials::TestCredentials::new("us-east-1");
    Ok(collection::Resources::new(config, &credentials).await?.executor)
}

async fn fifty_calls(executor: &ApiExecutor) -> Result<Duration, ApiError> {
    let started = Instant::now();
    stream::iter(0..50)
        .then(|_| executor.execute(KEY, || async { Ok::<(), ApiError>(()) }))
        .try_collect::<Vec<_>>()
        .await?;
    Ok(started.elapsed())
}

#[tokio::test(start_paused = true)]
async fn omitted_rate_policy_does_not_add_pacing() -> TestResult {
    // Given: the sweep config omits rate settings.
    // When: fifty successful calls execute through the configured client.
    // Then: no client-side pacing adds elapsed time.
    let unpaced = executor(&SweepConfig {
        max_rps: None,
        ..config()
    })
    .await?;
    let elapsed = fifty_calls(&unpaced).await?;
    assert_eq!(elapsed, Duration::ZERO);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn explicit_initial_rate_removes_the_cold_ramp_without_exceeding_the_ceiling() -> TestResult {
    // Given: one client uses an explicit 10 RPS ceiling.
    // When: another client opts into an initial 100 RPS.
    // Then: the raised rate completes sooner without exceeding its ceiling.
    let baseline = executor(&SweepConfig {
        max_rps: Some(10),
        ..config()
    })
    .await?;
    let baseline_elapsed = fifty_calls(&baseline).await?;
    let raised = executor(&SweepConfig {
        initial_rps: Some(100),
        ..config()
    })
    .await?;
    let raised_elapsed = fifty_calls(&raised).await?;
    assert!(baseline_elapsed >= Duration::from_millis(4_800));
    assert!(raised_elapsed >= Duration::from_millis(490));
    assert!(raised_elapsed <= Duration::from_millis(550));
    assert!(raised_elapsed < baseline_elapsed);
    assert!(
        raised
            .bucket_rates()
            .iter()
            .all(|(_, rate, _)| *rate <= 100)
    );
    Ok(())
}

async fn overlapping_calls(
    per_bucket: Option<usize>,
) -> Result<(usize, Duration), Box<dyn std::error::Error>> {
    let executor = executor(&SweepConfig {
        initial_rps: Some(10_000),
        max_rps: Some(10_000),
        per_bucket_concurrency: per_bucket,
        ..config()
    })
    .await?;
    let active = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let start = Instant::now();
    stream::iter(0..32)
        .map(|_| {
            executor.execute(KEY, || async {
                let count = active.fetch_add(1, Ordering::SeqCst).saturating_add(1);
                peak.fetch_max(count, Ordering::SeqCst);
                sleep(Duration::from_millis(500)).await;
                active.fetch_sub(1, Ordering::SeqCst);
                Ok::<(), ApiError>(())
            })
        })
        .buffer_unordered(32)
        .try_collect::<Vec<_>>()
        .await?;
    assert_eq!(active.load(Ordering::SeqCst), 0);
    Ok((peak.load(Ordering::SeqCst), start.elapsed()))
}

#[tokio::test(start_paused = true)]
async fn account_window_uses_full_concurrency_and_explicit_bucket_limit_is_preserved() -> TestResult
{
    // Given: both clients have a 32-request account window.
    // When: one uses the full window and one explicitly caps its bucket at 16.
    // Then: observed in-flight calls respect each respective limit.
    let (default_peak, default_elapsed) = overlapping_calls(None).await?;
    let (limited_peak, limited_elapsed) = overlapping_calls(Some(16)).await?;
    assert_eq!(default_peak, 32);
    assert_eq!(limited_peak, 16);
    assert!(default_elapsed < limited_elapsed);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn explicit_initial_rate_still_obeys_throttle_reduction_and_retry_after() -> TestResult {
    let executor = executor(&SweepConfig {
        initial_rps: Some(100),
        ..config()
    })
    .await?;
    let start = Instant::now();
    let success = executor
        .execute(KEY, || async {
            if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(ApiError::RetryAfter {
                    kind: RetryKind::Throttled,
                    message: "fixture throttle".into(),
                    retry_after: RetryAfter::Delay(Duration::from_secs(2)),
                })
            } else {
                Ok(Instant::now())
            }
        })
        .await?;
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert!(success.duration_since(start) >= Duration::from_secs(2));
    assert!(
        executor
            .bucket_rates()
            .iter()
            .all(|(_, rate, _)| *rate == 70)
    );
    Ok(())
}

#[test]
fn invalid_initial_rate_and_bucket_bounds_are_rejected_before_transport_creation() {
    for invalid in [
        SweepConfig {
            initial_rps: Some(0),
            ..config()
        },
        SweepConfig {
            initial_rps: Some(101),
            ..config()
        },
        SweepConfig {
            initial_rps: Some(100_001),
            max_rps: None,
            ..config()
        },
        SweepConfig {
            initial_rps: Some(1),
            max_rps: None,
            max_rps_milli: Some(500),
            ..config()
        },
        SweepConfig {
            per_bucket_concurrency: Some(0),
            ..config()
        },
        SweepConfig {
            per_bucket_concurrency: Some(33),
            ..config()
        },
        SweepConfig {
            account_execution_workers: 0,
            ..config()
        },
        SweepConfig {
            account_execution_workers: 33,
            ..config()
        },
    ] {
        assert!(invalid.validate().is_err());
    }
}
