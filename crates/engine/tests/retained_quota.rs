use futures_util::FutureExt;
use inventory_engine::limiter::{
    AdaptiveLimits, ApiError, BucketLimits, BucketPolicy, ExecutorConfig, ExecutorQuotaState,
    MAX_RETAINED_QUOTA_ENTRIES, PeriodLimits, QuotaBudget, RetryAfter, RetryKind,
};
use std::{
    collections::BTreeMap,
    error::Error,
    future::pending,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::time::{Instant, advance, sleep};

type TestResult = Result<(), Box<dyn Error>>;

fn config(rate: u32) -> ExecutorConfig {
    ExecutorConfig {
        global_concurrency: 4,
        per_bucket_concurrency: Some(2),
        requests_per_second: Some(rate),
        max_attempts: 1,
        attempt_timeout_ms: 5_000,
        max_backoff_ms: 1,
    }
}

fn fixed(rate: u32) -> BucketPolicy {
    BucketPolicy::PerSecond(BucketLimits {
        requests_per_second: rate,
        concurrency: 2,
    })
}

fn state(budget: &QuotaBudget, rate: u32) -> Result<ExecutorQuotaState, ApiError> {
    ExecutorQuotaState::new(config(rate), fixed(rate), BTreeMap::new(), budget.clone())
}

fn hint(kind: RetryKind, delay: Duration) -> ApiError {
    ApiError::RetryAfter {
        kind,
        message: "fixture cooldown".into(),
        retry_after: RetryAfter::Delay(delay),
    }
}

fn exhausted<T>(value: &Result<T, ApiError>) -> bool {
    matches!(value, Err(ApiError::Exhausted(_)))
}

#[tokio::test(start_paused = true)]
async fn second_job_starts_after_the_first_jobs_last_admission() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 1)?;
    let first = quota.begin_job()?;
    let start = first
        .execute("account/region/service", || async { Ok(Instant::now()) })
        .await?;
    assert_eq!(first.stats().attempts, 1);
    drop(first);
    let second = quota.begin_job()?;
    assert_eq!(second.stats().attempts, 0);
    assert_eq!(second.stats().successes, 0);
    let next = second
        .execute("account/region/service", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_secs(1));
    assert_eq!(second.stats().attempts, 1);
    assert_eq!(second.stats().successes, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn final_attempt_retry_after_survives_job_return() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 100)?;
    let first = quota.begin_job()?;
    let start = Instant::now();
    let outcome = first
        .execute("bucket", || async {
            Err::<(), _>(hint(RetryKind::Transient, Duration::from_secs(30)))
        })
        .await;
    assert!(exhausted(&outcome));
    drop(first);
    let second = quota.begin_job()?;
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_secs(30));
    assert_eq!(second.stats().server_delays, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelled_retry_after_job_returns_exact_cooldown_and_fresh_cancellation() -> TestResult {
    let budget = QuotaBudget::new(8)?;
    let quota = ExecutorQuotaState::new(
        ExecutorConfig {
            max_attempts: 3,
            ..config(100)
        },
        fixed(100),
        BTreeMap::new(),
        budget,
    )?;
    let first = quota.begin_job()?;
    let start = Instant::now();
    let request = first.execute("bucket", || async {
        Err::<(), _>(hint(RetryKind::Transient, Duration::from_secs(30)))
    });
    let cancel = async {
        sleep(Duration::from_millis(50)).await;
        first.cancel();
    };
    let (outcome, ()) = tokio::join!(request, cancel);
    assert_eq!(outcome, Err(ApiError::Cancelled));
    assert_eq!(first.stats().attempts, 1);
    drop(first);
    let second = quota.begin_job()?;
    assert!(!second.is_cancelled());
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_secs(30));
    assert_eq!(second.stats().cancelled, 0);
    assert_eq!(second.stats().attempts, 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn negative_learning_survives_a_new_job_without_pressure() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 8)?;
    let first = quota.begin_job()?;
    let start = Instant::now();
    let outcome = first
        .execute("bucket", || async {
            Err::<(), _>(ApiError::Throttled("fixture".into()))
        })
        .await;
    assert!(exhausted(&outcome));
    drop(first);
    let second = quota.begin_job()?;
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_millis(250));
    assert_eq!(second.stats().throttles, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn policy_override_and_fractional_spacing_survive_job_boundaries() -> TestResult {
    let quota = ExecutorQuotaState::new(
        config(100),
        fixed(100),
        BTreeMap::from([(
            "slow".into(),
            BucketPolicy::PerPeriod(PeriodLimits {
                requests: 1,
                period_ms: 2_500,
                concurrency: 1,
            }),
        )]),
        QuotaBudget::new(8)?,
    )?;
    let first = quota.begin_job()?;
    let start = first
        .execute("slow", || async { Ok(Instant::now()) })
        .await?;
    drop(first);
    let second = quota.begin_job()?;
    let ordinary = second
        .execute("ordinary", || async { Ok(Instant::now()) })
        .await?;
    assert_eq!(ordinary, start);
    let slow = second
        .execute("slow", || async { Ok(Instant::now()) })
        .await?;
    assert!(slow.duration_since(start) >= Duration::from_millis(2_500));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn rejected_hint_is_job_local_but_lower_learned_rate_survives() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 8)?;
    let first = quota.begin_job()?;
    let start = Instant::now();
    let outcome = first
        .execute("bucket", || async {
            Err::<(), _>(ApiError::RetryAfter {
                kind: RetryKind::Throttled,
                message: "invalid".into(),
                retry_after: RetryAfter::Invalid,
            })
        })
        .await;
    assert!(matches!(outcome, Err(ApiError::RetryAfterRejected(_))));
    assert!(matches!(
        first.execute("bucket", || async { Ok(()) }).await,
        Err(ApiError::RetryAfterRejected(_))
    ));
    drop(first);
    let second = quota.begin_job()?;
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(start) >= Duration::from_millis(250));
    assert_eq!(second.stats().rejected_retry_hints, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cloned_context_refuses_overlap_and_drop_returns_the_loan() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 1)?;
    let clone = quota.clone();
    let first = quota.begin_job()?;
    assert!(exhausted(&clone.begin_job()));
    first.cancel();
    drop(first);
    let second = clone.begin_job()?;
    second.execute("bucket", || async { Ok(()) }).await?;
    assert!(exhausted(&quota.begin_job()));
    drop(second);
    assert!(quota.begin_job().is_ok());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dropping_a_pending_call_releases_permits_without_forgetting_its_start() -> TestResult {
    let quota = state(&QuotaBudget::new(8)?, 1)?;
    let first = quota.begin_job()?;
    let started = Instant::now();
    let entered = AtomicBool::new(false);
    let result = first
        .execute("bucket", || async {
            entered.store(true, Ordering::Relaxed);
            pending::<Result<(), ApiError>>().await
        })
        .now_or_never();
    assert!(result.is_none());
    assert!(entered.load(Ordering::Relaxed));
    assert_eq!(first.stats().in_flight, 0);
    assert_eq!(first.stats().cancelled, 1);
    drop(first);
    let second = quota.begin_job()?;
    let next = second
        .execute("bucket", || async { Ok(Instant::now()) })
        .await?;
    assert!(next.duration_since(started) >= Duration::from_secs(1));
    Ok(())
}

#[test]
fn aggregate_budget_has_explicit_bounds() {
    assert!(QuotaBudget::new(0).is_err());
    assert!(QuotaBudget::new(MAX_RETAINED_QUOTA_ENTRIES + 1).is_err());
    assert!(QuotaBudget::new(MAX_RETAINED_QUOTA_ENTRIES).is_ok());
}

#[tokio::test(start_paused = true)]
async fn aggregate_budget_counts_accounts_and_refuses_before_dispatch() -> TestResult {
    let budget = QuotaBudget::new(2)?;
    let first = state(&budget, 1)?;
    let second = state(&budget, 1)?;
    let one = first.begin_job()?;
    let two = second.begin_job()?;
    one.execute("same-key", || async { Ok(()) }).await?;
    two.execute("same-key", || async { Ok(()) }).await?;
    assert_eq!(budget.retained_entries(), 2);
    let called = AtomicBool::new(false);
    let outcome = two
        .execute("extra", || async {
            called.store(true, Ordering::Relaxed);
            Ok(())
        })
        .await;
    assert!(exhausted(&outcome));
    assert!(!called.load(Ordering::Relaxed));
    drop(one);
    drop(two);
    drop(first);
    assert_eq!(budget.retained_entries(), 1);
    drop(second);
    assert_eq!(budget.retained_entries(), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn pressure_waits_for_the_exact_spacing_boundary_before_expiry() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = state(&budget, 10)?;
    let second = state(&budget, 10)?;
    let one = first.begin_job()?;
    one.execute("old", || async { Ok(()) }).await?;
    drop(one);
    let two = second.begin_job()?;
    advance(Duration::from_millis(99)).await;
    assert!(exhausted(&two.execute("new", || async { Ok(()) }).await));
    advance(Duration::from_millis(1)).await;
    two.execute("new", || async { Ok(()) }).await?;
    assert_eq!(budget.retained_entries(), 1);
    assert_eq!(first.begin_job()?.stats().active_buckets, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn pressure_never_forgets_a_live_server_cooldown() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = state(&budget, 100)?;
    let second = state(&budget, 100)?;
    let one = first.begin_job()?;
    assert!(exhausted(
        &one.execute("old", || async {
            Err::<(), _>(hint(RetryKind::Transient, Duration::from_secs(2)))
        })
        .await
    ));
    one.cancel();
    drop(one);
    let two = second.begin_job()?;
    advance(Duration::from_millis(1_999)).await;
    assert!(exhausted(&two.execute("new", || async { Ok(()) }).await));
    advance(Duration::from_millis(1)).await;
    two.execute("new", || async { Ok(()) }).await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn negative_learning_expires_only_after_five_idle_minutes_under_pressure() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = state(&budget, 100)?;
    let second = state(&budget, 100)?;
    let one = first.begin_job()?;
    assert!(exhausted(
        &one.execute("old", || async {
            Err::<(), _>(ApiError::Throttled("fixture".into()))
        })
        .await
    ));
    drop(one);
    let two = second.begin_job()?;
    advance(Duration::from_millis(299_999)).await;
    assert!(exhausted(&two.execute("new", || async { Ok(()) }).await));
    advance(Duration::from_millis(1)).await;
    two.execute("new", || async { Ok(()) }).await?;
    assert_eq!(first.begin_job()?.stats().active_buckets, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn positive_only_adaptive_learning_may_expire_to_a_slower_initial_rate() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = ExecutorQuotaState::new(
        config(100),
        BucketPolicy::Adaptive(AdaptiveLimits {
            start_rps: 10,
            floor_rps: 1,
            ceiling_rps: 100,
            concurrency: 2,
        }),
        BTreeMap::new(),
        budget.clone(),
    )?;
    let second = state(&budget, 100)?;
    let one = first.begin_job()?;
    one.execute("old", || async { Ok(()) }).await?;
    assert_eq!(one.bucket_rates().first().map(|value| value.2), Some(1));
    drop(one);
    advance(Duration::from_secs(1)).await;
    let two = second.begin_job()?;
    two.execute("new", || async { Ok(()) }).await?;
    assert_eq!(first.begin_job()?.stats().active_buckets, 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn pressure_does_not_evict_an_active_account_even_after_all_deadlines_pass() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = state(&budget, 100)?;
    let second = state(&budget, 100)?;
    let one = first.begin_job()?;
    one.execute("old", || async { Ok(()) }).await?;
    advance(Duration::from_secs(600)).await;
    let two = second.begin_job()?;
    assert!(exhausted(&two.execute("new", || async { Ok(()) }).await));
    drop(one);
    two.execute("new", || async { Ok(()) }).await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn one_protected_bucket_does_not_pin_other_expired_account_entries() -> TestResult {
    let budget = QuotaBudget::new(3)?;
    let first = state(&budget, 100)?;
    let second = state(&budget, 100)?;
    let one = first.begin_job()?;
    assert!(exhausted(
        &one.execute("throttled", || async {
            Err::<(), _>(ApiError::Throttled("fixture".into()))
        })
        .await
    ));
    one.execute("healthy-a", || async { Ok(()) }).await?;
    one.execute("healthy-b", || async { Ok(()) }).await?;
    drop(one);
    advance(Duration::from_secs(1)).await;
    let two = second.begin_job()?;
    two.execute("new-a", || async { Ok(()) }).await?;
    two.execute("new-b", || async { Ok(()) }).await?;
    assert_eq!(budget.retained_entries(), 3);
    let resumed = first.begin_job()?;
    assert_eq!(resumed.stats().active_buckets, 1);
    resumed.execute("throttled", || async { Ok(()) }).await?;
    assert!(exhausted(&two.execute("new-c", || async { Ok(()) }).await));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn ten_thousand_retained_account_contexts_reuse_a_sixty_four_key_budget() -> TestResult {
    let budget = QuotaBudget::new(64)?;
    let mut accounts = Vec::new();
    for _ in 0..10_000 {
        let context = state(&budget, 1_000)?;
        let job = context.begin_job()?;
        for key in 0..8 {
            job.execute(&format!("service-{key}"), || async { Ok(()) })
                .await?;
        }
        drop(job);
        accounts.push(context);
        advance(Duration::from_millis(1)).await;
        assert!(budget.retained_entries() <= 64);
    }
    assert_eq!(accounts.len(), 10_000);
    assert_eq!(budget.capacity(), 64);
    drop(accounts);
    assert_eq!(budget.retained_entries(), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn adaptive_throttle_hold_is_protected_even_above_the_initial_rate() -> TestResult {
    let budget = QuotaBudget::new(1)?;
    let first = ExecutorQuotaState::new(
        config(100),
        BucketPolicy::Adaptive(AdaptiveLimits {
            start_rps: 10,
            floor_rps: 1,
            ceiling_rps: 100,
            concurrency: 2,
        }),
        BTreeMap::new(),
        budget.clone(),
    )?;
    let one = first.begin_job()?;
    for _ in 0..200 {
        one.execute("old", || async { Ok(()) }).await?;
    }
    assert!(exhausted(
        &one.execute("old", || async {
            Err::<(), _>(ApiError::Throttled("fixture".into()))
        })
        .await
    ));
    assert!(one.bucket_rates().first().is_some_and(|rate| rate.1 > 10));
    drop(one);
    let second = state(&budget, 100)?;
    let two = second.begin_job()?;
    advance(Duration::from_secs(1)).await;
    assert!(exhausted(&two.execute("new", || async { Ok(()) }).await));
    advance(Duration::from_secs(299)).await;
    two.execute("new", || async { Ok(()) }).await?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn moving_a_learned_key_between_maps_does_not_charge_the_budget_twice() -> TestResult {
    let budget = QuotaBudget::new(inventory_engine::limiter::MAX_BUCKETS + 1)?;
    let quota = ExecutorQuotaState::new(
        config(100),
        BucketPolicy::Adaptive(AdaptiveLimits {
            start_rps: 10,
            floor_rps: 1,
            ceiling_rps: 100,
            concurrency: 2,
        }),
        BTreeMap::new(),
        budget.clone(),
    )?;
    let first = quota.begin_job()?;
    for key in 0..=inventory_engine::limiter::MAX_BUCKETS {
        first
            .execute(&format!("bucket-{key:08}"), || async { Ok(()) })
            .await?;
        advance(Duration::from_millis(1)).await;
    }
    assert!(first.stats().learned_rates > 0);
    assert_eq!(budget.retained_entries(), budget.capacity());
    drop(first);
    let second = quota.begin_job()?;
    second
        .execute("bucket-00000000", || async { Ok(()) })
        .await?;
    assert_eq!(budget.retained_entries(), budget.capacity());
    assert_eq!(second.stats().attempts, 1);
    Ok(())
}
