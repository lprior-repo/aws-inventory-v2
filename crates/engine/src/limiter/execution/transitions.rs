use super::*;
use proptest::prelude::*;

#[test]
fn timing_window_closes_once_at_full_precision() {
    let start = Instant::now();
    let elapsed = Duration::from_nanos(123_456);
    let end = start.checked_add(elapsed).unwrap_or(start);
    let mut window = TimingWindow(Some(start));
    assert_eq!(window.close_at(end), Some(elapsed));
    assert_eq!(window.close_at(end), None);
    assert_eq!(
        TimingWindow(Some(end)).close_at(start),
        Some(Duration::ZERO)
    );
}

proptest! {
    #[test]
    fn mixed_failures_use_independent_budgets(limit in 1..=MAX_ATTEMPTS, ceiling in 1..=MAX_DURATION_MS, events in prop::collection::vec(0u8..3, 1..30)) {
        let config = ExecutorConfig { max_attempts: limit, max_backoff_ms: ceiling, ..ExecutorConfig::default() };
        let mut state = RetryState::default();
        let mut ordinary = 0_u32;
        let mut throttles = 0_u32;
        let mut timed_out = false;
        for (ordinal,event) in events.into_iter().enumerate() {
            prop_assert_eq!(usize::try_from(state.ordinal()).ok(), Some(ordinal));
            let (error,index,cap,stop) = match event {
                0 => (ApiError::Throttled(String::new()), throttles, ceiling.min(1200), throttles == 8),
                1 => (ApiError::Timeout, ordinary, ceiling, timed_out || ordinary == limit.saturating_sub(1)),
                2..=u8::MAX => (ApiError::Transient(String::new()), ordinary, ceiling, ordinary == limit.saturating_sub(1)),
            };
            let outcome = state.failure(error.clone(),config);
            if stop {
                prop_assert_eq!(outcome,Err(exhausted(error)));
                break;
            }
            prop_assert_eq!(outcome,Ok(Backoff { index, ceiling_ms: cap }));
            if event == 0 { throttles = throttles.saturating_add(1); }
            else { ordinary = ordinary.saturating_add(1); timed_out |= event == 1; }
        }
    }
}

#[test]
fn cancellation_and_denial_leave_budgets_untouched() {
    let mut state = RetryState::default();
    for error in [ApiError::Cancelled, ApiError::Denied(String::new())] {
        assert_eq!(
            state.failure(error.clone(), ExecutorConfig::default()),
            Err(error)
        );
    }
    assert_eq!(state.ordinal(), 0);
}

#[test]
fn ninth_throttle_exhausts_even_with_attempts_left() {
    let mut state = RetryState::default();
    let error = ApiError::Throttled(String::new());
    for index in 0..8 {
        assert_eq!(
            state.failure(error.clone(), ExecutorConfig::default()),
            Ok(Backoff {
                index,
                ceiling_ms: 1200
            })
        );
    }
    assert_eq!(
        state.failure(error.clone(), ExecutorConfig::default()),
        Err(exhausted(error))
    );
}

#[tokio::test(start_paused = true)]
async fn pending_operations_timeout_twice_and_fail_once() -> Result<(), ApiError> {
    assert_timeout_stats(ApiExecutor::new(ExecutorConfig::default())?).await;
    Ok(())
}

async fn assert_timeout_stats(executor: ApiExecutor) {
    let result = executor
        .execute("timeout", std::future::pending::<Result<(), ApiError>>)
        .await;
    assert_eq!(result, Err(exhausted(ApiError::Timeout)));
    let stats = executor.stats();
    assert_eq!(
        (
            stats.timeouts,
            stats.attempts,
            stats.retries,
            stats.failures
        ),
        (2, 2, 1, 1)
    );
}

#[derive(Default)]
struct Observer(AtomicU64);

impl ExecutionTimingObserver for Observer {
    fn internal_admission(&self, _: Duration) {}
    fn attempt_elapsed(&self, _: Duration, _: bool) {}
    fn retry_sleep(&self, elapsed: Duration) {
        self.0.store(
            u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }
}

#[tokio::test(start_paused = true)]
async fn dropping_backoff_records_precise_sleep_and_one_cancellation() -> Result<(), ApiError> {
    assert_backoff_cancellation(ApiExecutor::new(ExecutorConfig::default())?).await;
    Ok(())
}

async fn assert_backoff_cancellation(mut executor: ApiExecutor) {
    executor.jitter_seed = 42;
    let observer = Observer::default();
    let completion = tokio::select! {
        biased;
        result = executor.execute_scheduled_timed("drop", AdmissionPolicy::default(), || async { Err::<(),_>(ApiError::Timeout) }, Some(&observer)) => Some(result),
        () = tokio::time::advance(Duration::from_nanos(123_456)) => None,
    };
    assert_eq!(completion, None);
    assert_eq!(observer.0.load(Ordering::Relaxed), 123_456);
    let stats = executor.stats();
    assert_eq!(
        (stats.cancelled, stats.failures, stats.in_flight),
        (1, 0, 0)
    );
}
