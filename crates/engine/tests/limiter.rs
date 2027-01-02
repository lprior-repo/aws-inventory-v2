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

use std::{
    cell::Cell,
    error::Error,
    future::pending,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures_util::future::join_all;
use inventory_engine::limiter::{
    AdmissionPolicy, ApiError, ApiExecutor, BucketLimit, ExecutorConfig, MAX_BUCKETS,
    MAX_PACED_WAITERS_PER_BUCKET, MAX_THROTTLE_RETRIES, RequestClass, RetryAfter, RetryKind,
};
use tokio::sync::Barrier;
use tokio::time::{Instant, sleep, timeout};

type TestResult = Result<(), Box<dyn Error>>;

fn config(max_attempts: u32) -> ExecutorConfig {
    ExecutorConfig {
        max_attempts,
        attempt_timeout_ms: 5_000,
        max_backoff_ms: 1,
    }
}

fn is_bucket<'a>(limits: &'a [BucketLimit], key: &str) -> Option<&'a BucketLimit> {
    limits.iter().find(|limit| limit.bucket == key)
}

#[tokio::test]
async fn never_throttled_bucket_admits_all_concurrent_calls() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let count = 24;
    let barrier = Arc::new(Barrier::new(count + 1));
    let calls = (0..count).map(|_| {
        let barrier_copy = Arc::clone(&barrier);
        executor.execute("bucket", move || {
            let barrier_copy_2 = Arc::clone(&barrier_copy);
            async move {
                barrier_copy_2.wait().await;
                Ok(())
            }
        })
    });
    let (results, _) = timeout(Duration::from_secs(2), async {
        tokio::join!(join_all(calls), barrier.wait())
    })
    .await
    .map_err(|_| "unlimited bucket start barrier timed out")?;
    for result in results {
        result?;
    }
    let limits = executor.bucket_limits();
    let observed = is_bucket(&limits, "bucket").ok_or("bucket observation missing")?;
    assert_eq!(observed.peak_in_flight, u64::try_from(count)?);
    assert_eq!(observed.concurrency_target, None);
    assert_eq!(executor.service_window("bucket"), None);
    Ok(())
}

#[tokio::test]
async fn throttle_cuts_target_to_seventy_percent_of_in_flight() -> TestResult {
    let executor = ApiExecutor::new(ExecutorConfig {
        max_attempts: 1,
        max_backoff_ms: 30_000,
        ..config(1)
    })?;
    let count = 10;
    let barrier = Arc::new(Barrier::new(count + 1));
    let first_throttle = Arc::new(AtomicBool::new(true));
    let calls = (0..count).map(|index| {
        let barrier_copy = Arc::clone(&barrier);
        let first_throttle_copy = Arc::clone(&first_throttle);
        executor.execute("bucket", move || {
            let barrier_copy_2 = Arc::clone(&barrier_copy);
            let first_throttle_copy_2 = Arc::clone(&first_throttle_copy);
            async move {
                barrier_copy_2.wait().await;
                if index == 0 && first_throttle_copy_2.swap(false, Ordering::Relaxed) {
                    Err::<(), _>(ApiError::Throttled("first refusal".into()))
                } else {
                    pending().await
                }
            }
        })
    });
    let run = join_all(calls);
    let inspect = async {
        barrier.wait().await;
        loop {
            let limits = executor.bucket_limits();
            if let Some(observed) = is_bucket(&limits, "bucket")
                && observed.throttles > 0
            {
                assert_eq!(observed.in_flight_at_first_throttle, Some(10));
                assert_eq!(observed.concurrency_target, Some(7));
                executor.cancel();
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    let (results, ()) = timeout(Duration::from_secs(2), async { tokio::join!(run, inspect) })
        .await
        .map_err(|_| "adaptive throttle barrier timed out")?;
    for result in results {
        assert!(matches!(result, Err(ApiError::Cancelled)));
    }
    Ok(())
}

#[tokio::test]
async fn throttles_retry_beyond_max_attempts_until_success() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let calls = AtomicUsize::new(0);
    let result = timeout(
        Duration::from_secs(3),
        executor.execute("bucket", || {
            let count = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if count < 4 {
                    Err(ApiError::Throttled("retry".into()))
                } else {
                    Ok(count)
                }
            }
        }),
    )
    .await
    .map_err(|_| "throttle retry loop did not complete")??;
    assert_eq!(result, 4);
    assert_eq!(calls.load(Ordering::Relaxed), 5);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn paced_details_wait_outside_dispatch_while_discovery_uses_the_next_slot() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let detail = AdmissionPolicy {
        throttle_spacing: Some(Duration::from_millis(100)),
        pace_from_start: true,
        ..AdmissionPolicy::default()
    };
    let discovery = AdmissionPolicy {
        class: RequestClass::Discovery,
        ..detail
    };
    let start = Instant::now();
    let first = executor
        .dispatch_turn("shared", detail)
        .await?
        .ok_or("missing turn")?;
    let waiting = executor.dispatch_turn("shared", detail);
    tokio::pin!(waiting);
    assert!(futures_util::poll!(&mut waiting).is_pending());
    executor
        .execute_scheduled("shared", detail, || async { Ok(()) })
        .await?;
    drop(first);
    assert!(futures_util::poll!(&mut waiting).is_pending());
    assert!(executor.dispatch_turn("shared", discovery).await?.is_none());
    let next = executor.execute_scheduled("shared", discovery, || async { Ok(start.elapsed()) });
    let (listed, second) = tokio::join!(biased; next, waiting);
    assert_eq!(listed?, Duration::from_millis(100));
    let mut resolved_second = second?;
    let sent = executor
        .execute_scheduled("shared", detail, || {
            drop(resolved_second.take());
            async { Ok(start.elapsed()) }
        })
        .await?;
    assert_eq!(sent, Duration::from_millis(200));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn paced_waiters_are_bounded_and_released_with_their_turns() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let policy = AdmissionPolicy {
        throttle_spacing: Some(Duration::from_secs(1)),
        pace_from_start: true,
        ..AdmissionPolicy::default()
    };
    let held = executor
        .dispatch_turn("shared", policy)
        .await?
        .ok_or("missing turn")?;
    let mut waiting = Vec::new();
    for _ in 1..MAX_PACED_WAITERS_PER_BUCKET {
        let mut pending = Box::pin(executor.dispatch_turn("shared", policy));
        assert!(futures_util::poll!(pending.as_mut()).is_pending());
        waiting.push(pending);
    }
    assert_eq!(waiting.len(), MAX_PACED_WAITERS_PER_BUCKET - 1);
    let saturated = executor.dispatch_turn("shared", policy).await;
    assert!(matches!(saturated, Err(ApiError::BucketSaturated)));
    drop(waiting);
    drop(held);
    let turn = executor
        .dispatch_turn("shared", policy)
        .await?
        .ok_or("missing turn after waiters released")?;
    drop(turn);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancellation_releases_queued_details_without_blocking_other_buckets() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let policy = AdmissionPolicy {
        throttle_spacing: Some(Duration::from_secs(1)),
        pace_from_start: true,
        ..AdmissionPolicy::default()
    };
    let _held = executor
        .dispatch_turn("slow", policy)
        .await?
        .ok_or("missing turn")?;
    let pending = executor.dispatch_turn("slow", policy);
    tokio::pin!(pending);
    assert!(futures_util::poll!(&mut pending).is_pending());
    let start = Instant::now();
    let _other = executor
        .dispatch_turn("other", policy)
        .await?
        .ok_or("blocked peer")?;
    assert!(start.elapsed().is_zero());
    executor.cancel();
    assert!(matches!(pending.await, Err(ApiError::Cancelled)));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sustained_quota_refusals_preserve_retries_then_resume_at_the_base_interval() -> TestResult
{
    let executor = ApiExecutor::new(config(1))?;
    let policy = AdmissionPolicy {
        throttle_spacing: Some(Duration::from_secs(1)),
        ..AdmissionPolicy::default()
    };
    let start = Instant::now();
    let calls = (0..13).map(|_| {
        executor.execute_scheduled("versions", policy, || async {
            if start.elapsed() < Duration::from_secs(230) {
                Err(ApiError::Throttled("quota depleted".into()))
            } else {
                Ok(Instant::now())
            }
        })
    });
    let mut admitted = join_all(calls)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    admitted.sort_unstable();
    let first = admitted.first().ok_or("no successful reads")?;
    let last = admitted.last().ok_or("missing final read")?;
    assert!(*first >= start + Duration::from_secs(230));
    assert!(*last <= start + Duration::from_secs(260));
    assert!(admitted.windows(2).all(|pair| matches!(pair, [a, b]
        if b.duration_since(*a) >= Duration::from_secs(1))));
    Ok(())
}

#[tokio::test]
async fn always_throttled_call_exhausts_after_max_throttle_retries() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let calls = AtomicUsize::new(0);
    let result = timeout(
        Duration::from_secs(3),
        executor.execute("bucket", || {
            calls.fetch_add(1, Ordering::Relaxed);
            async { Err::<(), _>(ApiError::Throttled("always".into())) }
        }),
    )
    .await
    .map_err(|_| "always-throttled loop did not complete")?;
    assert_eq!(
        result,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Throttled,
            message: "throttled: always".to_owned(),
        })
    );
    assert_eq!(
        calls.load(Ordering::Relaxed),
        1 + usize::try_from(MAX_THROTTLE_RETRIES)?
    );
    Ok(())
}

#[tokio::test]
async fn throttle_burst_in_one_window_cuts_target_once() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let count = 10;
    let throttled = 8;
    let barrier = Arc::new(Barrier::new(count + 1));
    let calls = (0..count).map(|index| {
        let barrier_copy = Arc::clone(&barrier);
        let first_attempt = Arc::new(AtomicBool::new(true));
        executor.execute("bucket", move || {
            let barrier_copy_2 = Arc::clone(&barrier_copy);
            let first_attempt_copy = Arc::clone(&first_attempt);
            async move {
                if first_attempt_copy.swap(false, Ordering::Relaxed) {
                    barrier_copy_2.wait().await;
                    if index < throttled {
                        return Err(ApiError::Throttled("refusal".into()));
                    }
                }
                pending::<Result<(), ApiError>>().await
            }
        })
    });
    let run = join_all(calls);
    let inspect = async {
        barrier.wait().await;
        loop {
            let limits = executor.bucket_limits();
            if let Some(observed) = is_bucket(&limits, "bucket")
                && observed.throttles >= 8
            {
                assert_eq!(observed.throttles, 8);
                assert_eq!(observed.concurrency_target, Some(7));
                executor.cancel();
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    let (results, ()) = timeout(Duration::from_secs(2), async { tokio::join!(run, inspect) })
        .await
        .map_err(|_| "throttle burst barrier timed out")?;
    for result in results {
        assert!(matches!(result, Err(ApiError::Cancelled)));
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn service_window_is_shared_across_six_buckets_and_slow_starts() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let active = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let first_wave_peak = Arc::new(AtomicUsize::new(0));
    let successes = Arc::new(AtomicUsize::new(0));
    let keys = [
        "acct/us-east-1/svc/group-0",
        "acct/us-east-1/svc/group-1",
        "acct/us-east-1/svc/group-2",
        "acct/us-east-1/svc/group-3",
        "acct/us-east-1/svc/group-4",
        "acct/us-east-1/svc/group-5",
    ];
    let calls = keys.iter().cycle().take(60).map(|key| {
        let active_copy = Arc::clone(&active);
        let peak_copy = Arc::clone(&peak);
        let first_wave_peak_copy = Arc::clone(&first_wave_peak);
        let successes_copy = Arc::clone(&successes);
        executor.execute(key, move || {
            let active_copy_2 = Arc::clone(&active_copy);
            let peak_copy_2 = Arc::clone(&peak_copy);
            let first_wave_peak_copy_2 = Arc::clone(&first_wave_peak_copy);
            let successes_copy_2 = Arc::clone(&successes_copy);
            async move {
                let current = active_copy_2
                    .fetch_add(1, Ordering::Relaxed)
                    .saturating_add(1);
                peak_copy_2.fetch_max(current, Ordering::Relaxed);
                if successes_copy_2.load(Ordering::Relaxed) < 16 {
                    first_wave_peak_copy_2.fetch_max(current, Ordering::Relaxed);
                }
                sleep(Duration::from_millis(10)).await;
                successes_copy_2.fetch_add(1, Ordering::Relaxed);
                active_copy_2.fetch_sub(1, Ordering::Relaxed);
                Ok::<(), ApiError>(())
            }
        })
    });
    for result in join_all(calls).await {
        result?;
    }
    assert_eq!(peak.load(Ordering::Relaxed), 32);
    assert_eq!(first_wave_peak.load(Ordering::Relaxed), 16);
    let window = executor
        .service_window("acct/us-east-1/svc")
        .ok_or("service window observation missing")?;
    assert_eq!(window.concurrency_target, 64);
    assert_eq!(window.in_flight, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn service_throttle_cuts_shared_window_and_stops_new_admission() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let barrier = Arc::new(Barrier::new(17));
    let calls = (0..16).map(|index| {
        let barrier_copy = Arc::clone(&barrier);
        executor.execute(
            if index % 2 == 0 {
                "acct/us-east-1/svc/group-a"
            } else {
                "acct/us-east-1/svc/group-b"
            },
            move || {
                let barrier_copy_2 = Arc::clone(&barrier_copy);
                async move {
                    barrier_copy_2.wait().await;
                    if index == 0 {
                        Err(ApiError::Throttled("shared cutoff".into()))
                    } else {
                        pending::<Result<(), ApiError>>().await
                    }
                }
            },
        )
    });
    let run = join_all(calls);
    let inspect = async {
        barrier.wait().await;
        loop {
            if let Some(window) = executor.service_window("acct/us-east-1/svc")
                && window.concurrency_target < 16
            {
                assert!(window.concurrency_target <= 12);
                assert_eq!(window.in_flight, 15);
                assert_eq!(executor.stats().attempts, 16);
                executor.cancel();
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    let (results, ()) = timeout(Duration::from_secs(2), async { tokio::join!(run, inspect) })
        .await
        .map_err(|_| "service throttle cut timed out")?;
    for result in results {
        assert!(matches!(result, Err(ApiError::Cancelled)));
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dropping_admitted_future_releases_service_and_bucket_permits() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let started = Arc::new(tokio::sync::Notify::new());
    let mut call = Box::pin(executor.execute("acct/us-east-1/svc/group", {
        let started_copy = Arc::clone(&started);
        move || {
            let started_copy_2 = Arc::clone(&started_copy);
            async move {
                started_copy_2.notify_one();
                pending::<Result<(), ApiError>>().await
            }
        }
    }));
    tokio::select! {
        result = &mut call => return Err(format!("unexpected completion: {result:?}").into()),
        _ = started.notified() => {}
    }
    assert_eq!(
        executor
            .service_window("acct/us-east-1/svc")
            .map(|window| window.in_flight),
        Some(1)
    );
    drop(call);
    assert_eq!(
        executor
            .service_window("acct/us-east-1/svc")
            .map(|window| window.in_flight),
        Some(0)
    );
    executor
        .execute("acct/us-east-1/svc/group", || async { Ok(()) })
        .await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn service_throttle_is_shared_only_with_same_account_region_service() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let result = executor
        .execute("acct/us-east-1/svc/group-a", || async {
            Err::<(), _>(ApiError::Throttled("throttle".into()))
        })
        .await;
    assert!(matches!(result, Err(ApiError::RetryExhausted { .. })));
    executor
        .execute("acct/us-east-1/other/group", || async { Ok(()) })
        .await?;
    executor
        .execute("acct/us-west-2/svc/group", || async { Ok(()) })
        .await?;
    let other_service = executor
        .service_window("acct/us-east-1/other")
        .ok_or("other service window missing")?;
    let other_region = executor
        .service_window("acct/us-west-2/svc")
        .ok_or("other region window missing")?;
    let same_service = executor
        .service_window("acct/us-east-1/svc")
        .ok_or("service window missing")?;
    executor
        .execute("acct/us-east-1/svc/group-b", || async { Ok(()) })
        .await?;
    assert!(same_service.concurrency_target <= 11);
    assert_eq!(other_service.concurrency_target, 16);
    assert_eq!(other_region.concurrency_target, 16);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn two_timeouts_exhaust_before_max_attempts() -> TestResult {
    let executor = ApiExecutor::new(ExecutorConfig {
        attempt_timeout_ms: 1,
        ..config(5)
    })?;
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("bucket", || {
            calls.fetch_add(1, Ordering::Relaxed);
            async {
                sleep(Duration::from_millis(20)).await;
                Ok::<(), ApiError>(())
            }
        })
        .await;
    assert_eq!(
        result,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Timeout,
            message: "attempt timeout".to_owned(),
        })
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    assert_eq!(executor.stats().timeouts, 2);
    Ok(())
}
#[tokio::test]
async fn transient_errors_exhaust_at_max_attempts() -> TestResult {
    let executor = ApiExecutor::new(config(3))?;
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("bucket", || {
            calls.fetch_add(1, Ordering::Relaxed);
            async { Err::<(), _>(ApiError::Transient("temporary".into())) }
        })
        .await;
    assert_eq!(
        result,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Transient,
            message: "transient: temporary".to_owned(),
        })
    );
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    Ok(())
}

#[tokio::test]
async fn bucket_observations_include_evicted_throttled_buckets() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let first_attempt = AtomicBool::new(true);
    executor
        .execute("evicted", || {
            let result = if first_attempt.swap(false, Ordering::Relaxed) {
                Err(ApiError::Throttled("throttled".into()))
            } else {
                Ok(())
            };
            async move { result }
        })
        .await?;
    for index in 0..MAX_BUCKETS {
        let key = format!("bucket-{index}");
        executor.execute(&key, || async { Ok(()) }).await?;
    }
    let limits = executor.bucket_limits();
    let evicted = is_bucket(&limits, "evicted").ok_or("evicted bucket observation missing")?;
    assert_eq!(evicted.requests, 2);
    assert_eq!(evicted.throttles, 1);
    assert_eq!(evicted.peak_in_flight, 1);
    assert_eq!(evicted.in_flight_at_first_throttle, Some(1));
    assert_eq!(evicted.concurrency_target, Some(2));
    Ok(())
}

#[tokio::test]
async fn retry_after_cooldown_and_rejected_hint_path_are_preserved() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let start = Instant::now();
    let result = executor
        .execute("cooldown", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "wait".into(),
                retry_after: RetryAfter::Delay(Duration::from_millis(20)),
            })
        })
        .await;
    assert!(matches!(
        result,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Transient,
            ..
        })
    ));
    executor.execute("cooldown", || async { Ok(()) }).await?;
    assert!(Instant::now().duration_since(start) >= Duration::from_millis(20));
    let rejected = executor
        .execute("rejected", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "invalid".into(),
                retry_after: RetryAfter::Invalid,
            })
        })
        .await;
    assert!(matches!(
        rejected,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Transient,
            ..
        })
    ));
    executor.execute("rejected", || async { Ok(()) }).await?;
    sleep(Duration::from_millis(1)).await;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn retry_after_cooldown_admits_exactly_at_deadline() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let throttled = executor
        .execute("cooldown", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "wait".into(),
                retry_after: RetryAfter::Delay(Duration::from_millis(20)),
            })
        })
        .await;
    assert!(matches!(
        throttled,
        Err(ApiError::RetryExhausted {
            kind: RetryKind::Transient,
            ..
        })
    ));
    let cooldown_end = Instant::now() + Duration::from_millis(20);
    let admitted_at = Cell::new(None);
    let fresh = executor.execute("cooldown", || async {
        admitted_at.set(Some(Instant::now()));
        Ok(())
    });
    let blocked_before_cooldown = async {
        sleep(Duration::from_millis(19)).await;
        assert_eq!(admitted_at.get(), None);
    };
    let (inner_fresh, ()) = tokio::join!(fresh, blocked_before_cooldown);
    inner_fresh?;
    assert_eq!(admitted_at.get(), Some(cooldown_end));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn long_bucket_cooldown_does_not_delay_an_independent_bucket() -> TestResult {
    let executor = ApiExecutor::new(config(1))?;
    let cooldown = Duration::from_secs(12);
    let throttled = executor
        .execute("long-chain", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "long dependency cooldown".into(),
                retry_after: RetryAfter::Delay(cooldown),
            })
        })
        .await;
    assert!(matches!(throttled, Err(ApiError::RetryExhausted { .. })));

    let independent_at = Instant::now();
    let retry_at = independent_at + cooldown;
    let independent_started = Cell::new(None);
    let dependent_started = Cell::new(None);
    let (independent, dependent) = tokio::join!(
        executor.execute("independent", || async {
            independent_started.set(Some(Instant::now()));
            Ok(())
        }),
        executor.execute("long-chain", || async {
            dependent_started.set(Some(Instant::now()));
            Ok(())
        }),
    );
    independent?;
    dependent?;
    assert_eq!(independent_started.get(), Some(independent_at));
    assert_eq!(dependent_started.get(), Some(retry_at));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn bucket_retry_windows_measure_overlap_without_adding_jitter_twice() -> TestResult {
    for kind in [
        RetryKind::Transient,
        RetryKind::Timeout,
        RetryKind::Throttled,
    ] {
        let executor = ApiExecutor::with_seed(config(3), 17)?;
        let attempts = Cell::new(0_u8);
        let operation = executor.execute("slowed", || async {
            attempts.set(attempts.get().saturating_add(1));
            match attempts.get() {
                1 => Err(ApiError::RetryAfter {
                    kind,
                    message: "delay".into(),
                    retry_after: RetryAfter::Delay(Duration::from_secs(12)),
                }),
                _ => Ok(()),
            }
        });
        tokio::pin!(operation);
        assert!(futures_util::poll!(&mut operation).is_pending());
        assert!(executor.cooling_buckets()?.contains("slowed"));
        tokio::time::advance(Duration::from_secs(3)).await;
        let current = executor.bucket_limits();
        assert_eq!(
            is_bucket(&current, "slowed")
                .ok_or("missing bucket")?
                .cooldown_remaining_ms,
            9000
        );
        for _ in 0..32 {
            executor.execute("ready", || async { Ok(()) }).await?;
        }
        assert_eq!(attempts.get(), 1);
        operation.await?;
        assert!(executor.cooling_buckets()?.is_empty());
        let after = executor.bucket_limits();
        let slowed = is_bucket(&after, "slowed").ok_or("missing bucket")?;
        assert_eq!(
            (
                slowed.requests,
                slowed.cooldown_remaining_ms,
                slowed.longest_retry_chain_ms
            ),
            (2, 0, 12_000)
        );
        assert_eq!(
            is_bucket(&after, "ready")
                .ok_or("missing independent bucket")?
                .requests,
            32
        );
        assert_eq!(executor.stats().retries, 1);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn overlapping_server_directives_keep_the_latest_deadline_for_both_retries() -> TestResult {
    let executor = ApiExecutor::with_seed(config(3), 17)?;
    let barrier = Barrier::new(2);
    let start = Instant::now();
    let call = async |delay| {
        let first = Cell::new(true);
        executor
            .execute("shared", || async {
                if first.replace(false) {
                    barrier.wait().await;
                    Err(ApiError::RetryAfter {
                        kind: RetryKind::Transient,
                        message: "overlap".into(),
                        retry_after: RetryAfter::Delay(delay),
                    })
                } else {
                    Ok(start.elapsed())
                }
            })
            .await
    };
    let longest = Duration::from_secs(12);
    let (first, second) = tokio::join!(call(longest), call(Duration::from_secs(2)));
    assert_eq!((first?, second?), (longest, longest));
    let limits = executor.bucket_limits();
    let shared = is_bucket(&limits, "shared").ok_or("shared bucket missing")?;
    assert_eq!(
        (shared.requests, shared.longest_retry_chain_ms),
        (4, 12_000)
    );
    assert_eq!(executor.stats().retries, 2);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn hedge_outraces_a_primary_that_never_completes() -> TestResult {
    let executor = ApiExecutor::new(config(2))?.with_hedging();
    let calls = AtomicUsize::new(0);
    let start = Instant::now();
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    pending::<()>().await;
                    Ok(0_u64)
                } else {
                    sleep(Duration::from_millis(10)).await;
                    Ok(7_u64)
                }
            }
        })
        .await?;
    assert_eq!(result, 7);
    assert!(start.elapsed() >= Duration::from_millis(3_000));
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 2);
    assert_eq!(stats.hedges, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn exhausted_hedge_budget_returns_the_primary_outcome() -> TestResult {
    let executor = ApiExecutor::new(config(3))?.with_hedging();
    let calls = AtomicUsize::new(0);
    executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    pending::<()>().await;
                    Ok(0_u64)
                } else {
                    sleep(Duration::from_millis(10)).await;
                    Ok(7_u64)
                }
            }
        })
        .await?;
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    pending::<()>().await;
                    Ok(0_u64)
                } else {
                    sleep(Duration::from_millis(4_000)).await;
                    Ok(9_u64)
                }
            }
        })
        .await?;
    assert_eq!(result, 9);
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 3);
    assert_eq!(stats.hedges, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn primary_completing_before_the_delay_is_invoked_once() -> TestResult {
    let executor = ApiExecutor::new(config(2))?.with_hedging();
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    sleep(Duration::from_millis(500)).await;
                }
                Ok(3_u64)
            }
        })
        .await?;
    assert_eq!(result, 3);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 1);
    assert_eq!(stats.hedges, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn hedging_disabled_invokes_a_slow_primary_once() -> TestResult {
    let executor = ApiExecutor::new(config(2))?;
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    sleep(Duration::from_millis(4_000)).await;
                }
                Ok(5_u64)
            }
        })
        .await?;
    assert_eq!(result, 5);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 1);
    assert_eq!(stats.hedges, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn hedge_success_wins_when_the_primary_fails_after_the_hedge_started() -> TestResult {
    let executor = ApiExecutor::new(config(2))?.with_hedging();
    let calls = AtomicUsize::new(0);
    executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                match call {
                    0 => {
                        sleep(Duration::from_millis(3_050)).await;
                        Err::<(), _>(ApiError::Transient("primary failure".into()))
                    }
                    _ => {
                        sleep(Duration::from_millis(20)).await;
                        Ok(())
                    }
                }
            }
        })
        .await?;
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 2);
    assert_eq!(stats.hedges, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn both_attempts_failing_returns_the_primary_error() -> TestResult {
    let executor = ApiExecutor::new(config(1))?.with_hedging();
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                match call {
                    0 => {
                        sleep(Duration::from_millis(3_050)).await;
                        Err::<(), _>(ApiError::Transient("primary failure".into()))
                    }
                    _ => {
                        sleep(Duration::from_millis(20)).await;
                        Err(ApiError::Transient("hedge failure".into()))
                    }
                }
            }
        })
        .await;
    let Err(ApiError::RetryExhausted { kind, message }) = result else {
        return Err("expected the primary retry exhaustion".into());
    };
    assert_eq!(kind, RetryKind::Transient);
    assert_eq!(message, "transient: primary failure");
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let stats = executor.stats();
    assert_eq!(stats.attempts, 2);
    assert_eq!(stats.hedges, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn throttled_bucket_is_not_hedged() -> TestResult {
    let executor = ApiExecutor::new(config(2))?.with_hedging();
    let calls = AtomicUsize::new(0);
    let result = executor
        .execute("hedged", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    return Err(ApiError::Throttled("slow down".into()));
                }
                if call == 1 {
                    sleep(Duration::from_millis(4_000)).await;
                }
                Ok(11_u64)
            }
        })
        .await?;
    assert_eq!(result, 11);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let stats = executor.stats();
    assert_eq!(stats.hedges, 0);
    assert_eq!(stats.throttles, 1);
    Ok(())
}
#[tokio::test(start_paused = true)]
async fn retry_after_hint_above_maximum_waits_exactly_maximum_then_retries() -> TestResult {
    let executor = ApiExecutor::with_seed(config(2), 17)?;
    let start = Instant::now();
    let second = Cell::new(None);
    let result = executor
        .execute("capped-hint", || async {
            if second.replace(Some(Instant::now())) == None {
                Err::<(), _>(ApiError::RetryAfter {
                    kind: RetryKind::Transient,
                    message: "huge".into(),
                    retry_after: RetryAfter::Delay(Duration::from_secs(400)),
                })
            } else {
                Ok(())
            }
        })
        .await;
    assert!(result.is_ok());
    let second_at = second.get().ok_or("second attempt missing")?;
    assert_eq!(second_at, start + Duration::from_millis(300_000));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn retry_after_invalid_hint_uses_ordinary_backoff_then_retries() -> TestResult {
    let executor = ApiExecutor::with_seed(config(2), 17)?;
    let start = Instant::now();
    let second = Cell::new(None);
    let result = executor
        .execute("invalid-hint", || async {
            if second.replace(Some(Instant::now())) == None {
                Err::<(), _>(ApiError::RetryAfter {
                    kind: RetryKind::Transient,
                    message: "invalid".into(),
                    retry_after: RetryAfter::Invalid,
                })
            } else {
                Ok(())
            }
        })
        .await;
    assert!(result.is_ok());
    let second_at = second.get().ok_or("second attempt missing")?;
    assert!(second_at.duration_since(start) <= Duration::from_millis(1));
    Ok(())
}
