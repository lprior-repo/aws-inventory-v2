use super::{
    AdmissionPolicy, ApiError, ApiExecutor, AtomicU64, Bucket, Counters, Duration,
    ExecutionTimingObserver, Future, HEDGE_P99_FLOOR_MS, HEDGE_P99_SCALE, Instant, MAX_ERROR_CHARS,
    Ordering, RetryKind, TimingPhase, TimingSample, admission, increment, jitter_ms, millis,
    retry_wait_ms, sleep, timeout,
};
#[cfg(test)]
use super::{ExecutorConfig, ExecutorStats, RetryAfter};

pub(super) struct AttemptContext<'a> {
    pub(super) bucket: &'a Bucket,
    pub(super) policy: &'a AdmissionPolicy,
    pub(super) observer: Option<&'a dyn ExecutionTimingObserver>,
}

impl ApiExecutor {
    pub(super) async fn attempt<T, F, Fut>(
        &self,
        context: AttemptContext<'_>,
        attempt: u32,
        operation: &mut F,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let AttemptContext {
            bucket,
            policy,
            observer,
        } = context;
        let started =
            tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE).then(Instant::now);
        let admission = TimingSample::new(observer, TimingPhase::Admission);
        let permit = self.admit(bucket, policy).await?;
        drop(admission);
        if let Some(present_started) = started {
            tracing::trace!(target: "inventory_sched", kind = "api_admission",
                class = ?policy.class, attempt, waited_us = present_started.elapsed().as_micros());
        }
        increment(&self.counters.attempts);
        if attempt > 0 {
            increment(&self.counters.retries);
        }
        let attempt_timing = TimingSample::new(observer, TimingPhase::Attempt);
        let outcome = self.run_attempt(bucket, policy, operation).await;
        if let Some(timing) = attempt_timing {
            timing.finish(outcome.result.is_ok());
        }

        self.finish_attempt(bucket, outcome, policy, &permit)
    }

    async fn run_attempt<'a, T, F, Fut>(
        &'a self,
        bucket: &'a Bucket,
        policy: &AdmissionPolicy,
        operation: &mut F,
    ) -> Hedged<'a, T>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let limit = Duration::from_millis(self.config.attempt_timeout_ms);
        if self.hedging {
            tokio::select! {
                biased;
                () = self.cancellation.cancelled() => Hedged::alone(Err(ApiError::Cancelled)),
                outcome = timeout(limit, self.raced(bucket, policy, operation)) => match outcome {
                    Ok(result) => result,
                    Err(_) => Hedged::alone(Err(ApiError::Timeout)),
                }
            }
        } else {
            let result = tokio::select! {
                biased;
                () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
                outcome = timeout(limit, async { operation().await }) => match outcome {
                    Ok(result) => result,
                    Err(_) => Err(ApiError::Timeout),
                },
            };
            Hedged::alone(result)
        }
    }

    fn finish_attempt<T>(
        &self,
        bucket: &Bucket,
        outcome: Hedged<'_, T>,
        policy: &AdmissionPolicy,
        permit: &admission::AttemptPermit<'_>,
    ) -> Result<T, ApiError> {
        let Hedged {
            result,
            hedge,
            primary_error,
        } = outcome;
        self.feedback(bucket, &result, policy, permit)?;
        if let Some(present_primary_error) = primary_error
            && carries_pressure(&present_primary_error)
        {
            let primary_result: Result<(), ApiError> = Err(present_primary_error);
            self.feedback(bucket, &primary_result, policy, permit)?;
        }
        // A throttled hedge, or one carrying a server retry directive, still
        // tells the send gate that AWS pushed back, so its pressure is not
        // hidden behind a primary that happened to succeed.
        if let Some((hedge_result, hedge_permit)) = hedge
            && hedge_result.as_ref().err().is_some_and(carries_pressure)
        {
            self.feedback(bucket, &hedge_result, policy, &hedge_permit)?;
        }
        result
    }

    /// Runs the primary attempt and, once it outlives the hedge delay, races
    /// one hedged duplicate admitted through the same send gate. Hedges are
    /// skipped while the bucket is throttled or cooling down, and are capped at
    /// one percent of all attempts.
    async fn raced<'a, T, F, Fut>(
        &'a self,
        bucket: &'a Bucket,
        policy: &AdmissionPolicy,
        operation: &mut F,
    ) -> Hedged<'a, T>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let started = Instant::now();
        let primary = operation();
        tokio::pin!(primary);
        tokio::select! {
            biased;
            result = &mut primary => {
                self.observe_attempt(started.elapsed(), &result);
                return Hedged::alone(result);
            }
            () = sleep(Duration::from_millis(self.hedge_delay_ms())) => {}
        }
        let Some(mut reservation) = self.reserve_hedge(bucket) else {
            let result = primary.await;
            self.observe_attempt(started.elapsed(), &result);
            return Hedged::alone(result);
        };
        let hedge_permit = tokio::select! {
            biased;
            result = &mut primary => {
                self.observe_attempt(started.elapsed(), &result);
                return Hedged::alone(result);
            }
                admitted = self.admit(bucket, policy) => match admitted {
                Ok(permit) => permit,
                Err(_) => {
                    // The send gate refused a duplicate; the primary still owns
                    // the outcome.
                    drop(reservation);
                    let result = primary.await;
                    self.observe_attempt(started.elapsed(), &result);
                    return Hedged::alone(result);
                }
            },
        };
        increment(&self.counters.attempts);
        reservation.commit();
        let hedge = operation();
        tokio::pin!(hedge);
        let Resolution {
            result,
            hedge_result,
            primary_error,
        } = resolve_race(primary, hedge).await.resolve();
        self.observe_attempt(started.elapsed(), &result);
        Hedged {
            result,
            hedge: hedge_result.map(|outcome| (outcome, hedge_permit)),
            primary_error,
        }
    }

    fn reserve_hedge(&self, bucket: &Bucket) -> Option<HedgeReservation<'_>> {
        if bucket.concurrency.throttled() || !bucket.cooldown_elapsed(Instant::now()) {
            return None;
        }
        reserve_hedge_slot(&self.counters)
    }

    fn hedge_delay_ms(&self) -> u64 {
        let p99 = self.p99_ms.load(Ordering::Relaxed);
        p99.saturating_add(p99 / 2)
    }

    /// Tracks a rough p99 of successful attempt latency: each slower success
    /// moves it up by about 99/6400 of itself, each faster one down by 1/6400.
    fn observe_attempt<T>(&self, elapsed: Duration, result: &Result<T, ApiError>) {
        if result.is_err() {
            return;
        }
        let current = self.p99_ms.load(Ordering::Relaxed);
        self.p99_ms.store(
            next_p99(current, elapsed, self.config.attempt_timeout_ms),
            Ordering::Relaxed,
        );
    }

    pub(super) fn feedback<T>(
        &self,
        bucket: &Bucket,
        result: &Result<T, ApiError>,
        policy: &AdmissionPolicy,
        permit: &admission::AttemptPermit<'_>,
    ) -> Result<(), ApiError> {
        let epoch = permit.epoch();
        let service_epoch = permit.service_epoch();
        let kind = result.as_ref().err().and_then(retry_kind);
        match kind {
            Some(RetryKind::Throttled) => {
                increment(&self.counters.throttles);
            }
            Some(RetryKind::Timeout) => {
                increment(&self.counters.timeouts);
            }
            Some(RetryKind::Transient) | None => {}
        }
        if let (Some(window), Some(present_service_epoch)) =
            (bucket.service_concurrency.as_deref(), service_epoch)
        {
            match kind {
                Some(RetryKind::Throttled) => window.throttle(present_service_epoch),
                Some(RetryKind::Transient) | Some(RetryKind::Timeout) | None if result.is_ok() => {
                    window.success()
                }
                Some(RetryKind::Transient) | Some(RetryKind::Timeout) | None => {
                    window.reset_successes()
                }
            }
        }
        let outcome = bucket.feedback(result, &self.counters, policy, epoch);
        if matches!(outcome, Err(ApiError::RetryAfterRejected(_))) {
            increment(&self.counters.rejected_retry_hints);
        } else if matches!(result, Err(ApiError::RetryAfter { .. })) && outcome.is_ok() {
            increment(&self.counters.server_delays);
        }
        outcome
    }

    pub(super) async fn backoff(
        &self,
        key: &str,
        bucket: &Bucket,
        backoff: BackoffContext<'_>,
    ) -> Result<(), ApiError> {
        let BackoffContext {
            nonce,
            attempt,
            ceiling_ms,
            observer,
        } = backoff;
        let milliseconds = jitter_ms(self.jitter_seed, nonce, attempt, ceiling_ms)?;
        trace_backoff(key, bucket, milliseconds);
        let retry_sleep = TimingSample::new(observer, TimingPhase::RetrySleep);
        let result = tokio::select! {
            biased;
            () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
            () = sleep(Duration::from_millis(milliseconds)) => Ok(()),
        };
        drop(retry_sleep);
        result
    }
}

pub(super) struct BackoffContext<'a> {
    pub(super) nonce: u64,
    pub(super) attempt: u32,
    pub(super) ceiling_ms: u64,
    pub(super) observer: Option<&'a dyn ExecutionTimingObserver>,
}

fn trace_backoff(key: &str, bucket: &Bucket, milliseconds: u64) {
    if tracing::enabled!(tracing::Level::DEBUG) {
        let wait = match bucket.due_at() {
            Ok(Some(deadline)) => wait_at(Instant::now(), deadline, milliseconds),
            Ok(None) | Err(_) => milliseconds,
        };
        tracing::debug!(
            bucket = key,
            retry_wait_remaining_ms = wait,
            "earliest possible retry before another admission check"
        );
    }
}

fn wait_at(now: Instant, deadline: Instant, jitter: u64) -> u64 {
    retry_wait_ms(0, millis(deadline.saturating_duration_since(now)), jitter)
}

fn next_p99(current: u64, elapsed: Duration, timeout_ms: u64) -> u64 {
    let observed = millis(elapsed);

    let updated = if observed > current {
        current.saturating_add(current.saturating_mul(99) / HEDGE_P99_SCALE)
    } else {
        current.saturating_sub((current / HEDGE_P99_SCALE).max(1))
    };
    let ceiling = timeout_ms.max(HEDGE_P99_FLOOR_MS);
    updated.clamp(HEDGE_P99_FLOOR_MS, ceiling)
}

async fn resolve_race<T, Fut>(
    mut primary: std::pin::Pin<&mut Fut>,
    mut hedge: std::pin::Pin<&mut Fut>,
) -> Race<T>
where
    Fut: Future<Output = Result<T, ApiError>>,
{
    tokio::select! {
        biased;
        result = &mut primary => match result {
            Ok(value) => Race::Primary(value),
            Err(error) => Race::PrimaryFailed(error, hedge.await),
        },
        result = &mut hedge => match result {
            Ok(value) => Race::Duplicate(value),
            Err(error) => Race::DuplicateFailed(error, primary.await),
        },
    }
}

enum Race<T> {
    Primary(T),
    Duplicate(T),
    PrimaryFailed(ApiError, Result<T, ApiError>),
    DuplicateFailed(ApiError, Result<T, ApiError>),
}

struct Resolution<T> {
    result: Result<T, ApiError>,
    hedge_result: Option<Result<(), ApiError>>,
    primary_error: Option<ApiError>,
}

impl<T> Race<T> {
    fn resolve(self) -> Resolution<T> {
        let (result, hedge_result, primary_error) = match self {
            Self::Primary(value) => (Ok(value), None, None),
            Self::Duplicate(value) => (Ok(value), Some(Ok(())), None),
            Self::PrimaryFailed(error, Ok(value)) => (Ok(value), Some(Ok(())), Some(error)),
            Self::PrimaryFailed(error, Err(other)) => (Err(error), Some(Err(other)), None),
            Self::DuplicateFailed(error, result) => (result, Some(Err(error)), None),
        };
        Resolution {
            result,
            hedge_result,
            primary_error,
        }
    }
}

pub(super) struct Hedged<'a, T> {
    result: Result<T, ApiError>,
    hedge: Option<(Result<(), ApiError>, admission::AttemptPermit<'a>)>,
    primary_error: Option<ApiError>,
}

impl<T> Hedged<'_, T> {
    fn alone(result: Result<T, ApiError>) -> Self {
        Self {
            result,
            hedge: None,
            primary_error: None,
        }
    }
}

struct HedgeReservation<'a> {
    hedges: &'a AtomicU64,
    committed: bool,
}

impl HedgeReservation<'_> {
    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for HedgeReservation<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.hedges.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

fn reserve_hedge_slot(counters: &Counters) -> Option<HedgeReservation<'_>> {
    let attempts = counters.attempts.load(Ordering::Relaxed);
    let mut hedges = counters.hedges.load(Ordering::Relaxed);
    if hedges.saturating_mul(100) >= attempts {
        return None;
    }
    let mut exchanged = counters.hedges.compare_exchange_weak(
        hedges,
        hedges.saturating_add(1),
        Ordering::AcqRel,
        Ordering::Relaxed,
    );
    while let Err(actual) = exchanged {
        if actual.saturating_mul(100) >= attempts {
            return None;
        }
        hedges = actual;
        exchanged = counters.hedges.compare_exchange_weak(
            hedges,
            hedges.saturating_add(1),
            Ordering::AcqRel,
            Ordering::Relaxed,
        );
    }
    match exchanged {
        Ok(_) => Some(HedgeReservation {
            hedges: &counters.hedges,
            committed: false,
        }),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn successful_hedge_preserves_primary_throttle_feedback() -> Result<(), ApiError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 1,
            attempt_timeout_ms: 5_000,
            max_backoff_ms: 1,
        })?
        .with_hedging();
        let calls = AtomicUsize::new(0);
        let result = executor
            .execute("hedged-throttle", || {
                let call = calls.fetch_add(1, Ordering::Relaxed);
                async move {
                    if call == 0 {
                        sleep(Duration::from_millis(3_050)).await;
                        Err::<u64, _>(ApiError::Throttled("rate exceeded".into()))
                    } else {
                        sleep(Duration::from_millis(100)).await;
                        Ok(7_u64)
                    }
                }
            })
            .await?;
        assert_eq!(result, 7);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert_eq!(executor.stats().throttles, 1);
        assert_eq!(executor.bucket_limits()[0].throttles, 1);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn throttled_retry_after_hedge_feeds_back_when_primary_succeeds() -> Result<(), ApiError>
    {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 1,
            attempt_timeout_ms: 5_000,
            max_backoff_ms: 1,
        })?
        .with_hedging();
        let calls = AtomicUsize::new(0);
        let result = executor
            .execute("hedged-retry-after", || {
                let call = calls.fetch_add(1, Ordering::Relaxed);
                async move {
                    if call == 0 {
                        sleep(Duration::from_millis(3_100)).await;
                        Ok(7_u64)
                    } else {
                        Err(ApiError::RetryAfter {
                            kind: RetryKind::Throttled,
                            message: "slow down".into(),
                            retry_after: RetryAfter::Delay(Duration::from_secs(2)),
                        })
                    }
                }
            })
            .await?;
        assert_eq!(result, 7);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert_eq!(executor.stats().throttles, 1);
        assert!(
            executor
                .bucket_limits()
                .first()
                .is_some_and(|limit| limit.cooldown_remaining_ms > 0)
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn transient_retry_after_primary_keeps_cooldown_when_hedge_succeeds()
    -> Result<(), ApiError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 1,
            attempt_timeout_ms: 5_000,
            max_backoff_ms: 1,
        })?
        .with_hedging();
        let calls = AtomicUsize::new(0);
        let result = executor
            .execute("hedged-transient-retry-after", || {
                let call = calls.fetch_add(1, Ordering::Relaxed);
                async move {
                    if call == 0 {
                        sleep(Duration::from_millis(3_050)).await;
                        Err::<u64, _>(ApiError::RetryAfter {
                            kind: RetryKind::Transient,
                            message: "busy".into(),
                            retry_after: RetryAfter::Delay(Duration::from_secs(2)),
                        })
                    } else {
                        sleep(Duration::from_millis(100)).await;
                        Ok(7_u64)
                    }
                }
            })
            .await?;
        assert_eq!(result, 7);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert!(
            executor
                .bucket_limits()
                .first()
                .is_some_and(|limit| limit.cooldown_remaining_ms > 0)
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn sibling_throttle_between_primary_and_hedge_keeps_stale_epoch_pressure_off()
    -> Result<(), ApiError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 1,
            attempt_timeout_ms: 5_000,
            max_backoff_ms: 1,
        })?
        .with_hedging();
        let calls = AtomicUsize::new(0);
        let policy = AdmissionPolicy::default();
        let sibling_bucket = executor.bucket("acct/us-east-1/svc/group-b")?;
        let third_bucket = executor.bucket("acct/us-east-1/svc/group-c")?;
        let fourth_bucket = executor.bucket("acct/us-east-1/svc/group-d")?;
        let mut sibling_operation = || async {
            sleep(Duration::from_millis(500)).await;
            Err::<(), _>(ApiError::Throttled("sibling".into()))
        };
        let mut third_operation = || async {
            sleep(Duration::from_millis(600)).await;
            Ok::<(), _>(())
        };
        let mut fourth_operation = || async {
            sleep(Duration::from_millis(700)).await;
            Err::<(), _>(ApiError::Transient("fourth".into()))
        };
        let sibling = executor.attempt(
            AttemptContext {
                bucket: &sibling_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut sibling_operation,
        );
        let third = executor.attempt(
            AttemptContext {
                bucket: &third_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut third_operation,
        );
        let fourth = executor.attempt(
            AttemptContext {
                bucket: &fourth_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut fourth_operation,
        );
        let primary = executor.execute("acct/us-east-1/svc/group-a", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    sleep(Duration::from_millis(3_050)).await;
                    Err::<u64, _>(ApiError::Throttled("stale primary".into()))
                } else {
                    sleep(Duration::from_millis(100)).await;
                    Ok(7_u64)
                }
            }
        });
        let (sibling_result, third_result, fourth_result, result) =
            tokio::join!(sibling, third, fourth, primary);
        assert!(matches!(sibling_result, Err(ApiError::Throttled(_))));
        assert_eq!(third_result, Ok(()));
        assert!(matches!(fourth_result, Err(ApiError::Transient(_))));
        assert_eq!(result?, 7);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        let service = executor
            .service_window("acct/us-east-1/svc")
            .ok_or_else(|| ApiError::Permanent("service window missing".into()))?;
        assert_eq!(service.concurrency_target, 2);
        assert_eq!(service.in_flight, 0);
        let limits = executor.bucket_limits();
        let primary_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-a")
            .ok_or_else(|| ApiError::Permanent("primary bucket observation missing".into()))?;
        assert_eq!(primary_limit.throttles, 1);
        assert_eq!(primary_limit.concurrency_target, Some(1));
        let sibling_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-b")
            .ok_or_else(|| ApiError::Permanent("sibling bucket observation missing".into()))?;
        assert_eq!(sibling_limit.throttles, 1);
        assert_eq!(sibling_limit.concurrency_target, Some(1));
        let third_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-c")
            .ok_or_else(|| ApiError::Permanent("third bucket observation missing".into()))?;
        assert_eq!(third_limit.throttles, 0);
        assert_eq!(third_limit.concurrency_target, None);
        let fourth_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-d")
            .ok_or_else(|| ApiError::Permanent("fourth bucket observation missing".into()))?;
        assert_eq!(fourth_limit.throttles, 0);
        assert_eq!(fourth_limit.concurrency_target, None);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn current_hedge_pressure_cuts_the_newer_service_epoch() -> Result<(), ApiError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 1,
            attempt_timeout_ms: 5_000,
            max_backoff_ms: 1,
        })?
        .with_hedging();
        let calls = AtomicUsize::new(0);
        let policy = AdmissionPolicy::default();
        let sibling_bucket = executor.bucket("acct/us-east-1/svc/group-b")?;
        let third_bucket = executor.bucket("acct/us-east-1/svc/group-c")?;
        let fourth_bucket = executor.bucket("acct/us-east-1/svc/group-d")?;
        let mut sibling_operation = || async {
            sleep(Duration::from_millis(500)).await;
            Err::<(), _>(ApiError::Throttled("sibling".into()))
        };
        let mut third_operation = || async {
            sleep(Duration::from_millis(600)).await;
            Ok::<(), _>(())
        };
        let mut fourth_operation = || async {
            sleep(Duration::from_millis(700)).await;
            Err::<(), _>(ApiError::Transient("fourth".into()))
        };
        let sibling = executor.attempt(
            AttemptContext {
                bucket: &sibling_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut sibling_operation,
        );
        let third = executor.attempt(
            AttemptContext {
                bucket: &third_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut third_operation,
        );
        let fourth = executor.attempt(
            AttemptContext {
                bucket: &fourth_bucket,
                policy: &policy,
                observer: None,
            },
            0,
            &mut fourth_operation,
        );
        let primary = executor.execute("acct/us-east-1/svc/group-a", || {
            let call = calls.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    sleep(Duration::from_millis(3_050)).await;
                    Err::<u64, _>(ApiError::Transient("primary".into()))
                } else {
                    Err(ApiError::Throttled("current hedge".into()))
                }
            }
        });
        let (sibling_result, third_result, fourth_result, result) =
            tokio::join!(sibling, third, fourth, primary);
        assert!(matches!(sibling_result, Err(ApiError::Throttled(_))));
        assert_eq!(third_result, Ok(()));
        assert!(matches!(fourth_result, Err(ApiError::Transient(_))));
        assert!(matches!(
            result,
            Err(ApiError::RetryExhausted {
                kind: RetryKind::Transient,
                ..
            })
        ));
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        let service = executor
            .service_window("acct/us-east-1/svc")
            .ok_or_else(|| ApiError::Permanent("service window missing".into()))?;
        assert_eq!(service.concurrency_target, 1);
        assert_eq!(service.in_flight, 0);
        let limits = executor.bucket_limits();
        let primary_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-a")
            .ok_or_else(|| ApiError::Permanent("primary bucket observation missing".into()))?;
        assert_eq!(primary_limit.throttles, 1);
        assert_eq!(primary_limit.concurrency_target, Some(1));
        let sibling_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-b")
            .ok_or_else(|| ApiError::Permanent("sibling bucket observation missing".into()))?;
        assert_eq!(sibling_limit.throttles, 1);
        assert_eq!(sibling_limit.concurrency_target, Some(1));
        let third_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-c")
            .ok_or_else(|| ApiError::Permanent("third bucket observation missing".into()))?;
        assert_eq!(third_limit.throttles, 0);
        assert_eq!(third_limit.concurrency_target, None);
        let fourth_limit = limits
            .iter()
            .find(|limit| limit.bucket == "acct/us-east-1/svc/group-d")
            .ok_or_else(|| ApiError::Permanent("fourth bucket observation missing".into()))?;
        assert_eq!(fourth_limit.throttles, 0);
        assert_eq!(fourth_limit.concurrency_target, None);
        Ok(())
    }

    #[test]
    fn committed_hedge_reservations_obey_the_one_percent_cap() {
        let counters = Counters::default();
        counters.attempts.store(100, Ordering::Relaxed);
        let Some(mut reservation) = reserve_hedge_slot(&counters) else {
            panic!("first hedge reservation should fit");
        };
        reservation.commit();
        counters.attempts.store(100, Ordering::Relaxed);
        assert!(reserve_hedge_slot(&counters).is_none());
        counters.attempts.store(101, Ordering::Relaxed);
        assert!(reserve_hedge_slot(&counters).is_some());
    }

    #[test]
    fn concurrent_hedge_reservations_obey_the_one_percent_cap() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let counters = Arc::new(Counters::default());
        counters.attempts.store(100, Ordering::Relaxed);
        let barrier = Arc::new(Barrier::new(32));
        let workers: Vec<_> = (0..32)
            .map(|_| {
                let counters_copy = Arc::clone(&counters);
                let barrier_copy = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier_copy.wait();
                    let reservation = reserve_hedge_slot(&counters_copy);
                    barrier_copy.wait();
                    let reserved = reservation.is_some();
                    drop(reservation);
                    reserved
                })
            })
            .collect();
        let reservations = workers
            .into_iter()
            .map(|worker| worker.join().expect("reservation worker panicked"))
            .filter(|reserved| *reserved)
            .count();
        assert_eq!(reservations, 1);
        assert_eq!(counters.hedges.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn reservation_is_released_when_admission_is_abandoned() {
        let counters = Counters::default();
        counters.attempts.store(100, Ordering::Relaxed);
        let reservation = reserve_hedge_slot(&counters);
        assert!(reservation.is_some());
        drop(reservation);
        assert_eq!(counters.hedges.load(Ordering::Relaxed), 0);
    }
}

/// Errors whose feedback must reach the send gate even when another racer of
/// the same attempt succeeded: throttles (plain or with a retry directive) and
/// any server retry directive, whose cooldown must not be lost.
fn carries_pressure(error: &ApiError) -> bool {
    retry_kind(error) == Some(RetryKind::Throttled) || matches!(error, ApiError::RetryAfter { .. })
}

pub(super) fn retry_kind(error: &ApiError) -> Option<RetryKind> {
    match error {
        ApiError::Throttled(_) => Some(RetryKind::Throttled),
        ApiError::Transient(_) => Some(RetryKind::Transient),
        ApiError::Timeout => Some(RetryKind::Timeout),
        ApiError::RetryAfter { kind, .. } => Some(*kind),
        ApiError::Denied(_)
        | ApiError::Permanent(_)
        | ApiError::EndpointAbsent
        | ApiError::UnsupportedType(_)
        | ApiError::Cancelled
        | ApiError::BucketSaturated
        | ApiError::Exhausted(_)
        | ApiError::RetryExhausted { .. }
        | ApiError::Prerequisite(_)
        | ApiError::InvalidConfig(_)
        | ApiError::RetryAfterRejected(_) => None,
    }
}

pub(super) fn exhausted(error: ApiError) -> ApiError {
    let (kind, message) = match error {
        ApiError::Throttled(message) => (
            RetryKind::Throttled,
            format!("throttled: {}", bounded_message(&message)),
        ),
        ApiError::Transient(message) => (
            RetryKind::Transient,
            format!("transient: {}", bounded_message(&message)),
        ),
        ApiError::Timeout => (RetryKind::Timeout, "attempt timeout".to_owned()),
        ApiError::RetryAfter {
            kind,
            message,
            retry_after,
        } => (
            kind,
            format!(
                "{kind}: {}; server retry directive: {retry_after:?}",
                bounded_message(&message)
            ),
        ),
        ApiError::Denied(_)
        | ApiError::Permanent(_)
        | ApiError::EndpointAbsent
        | ApiError::UnsupportedType(_)
        | ApiError::Cancelled
        | ApiError::BucketSaturated
        | ApiError::Exhausted(_)
        | ApiError::RetryExhausted { .. }
        | ApiError::Prerequisite(_)
        | ApiError::InvalidConfig(_)
        | ApiError::RetryAfterRejected(_) => return error,
    };
    ApiError::RetryExhausted { kind, message }
}

pub(super) fn bounded_message(message: &str) -> String {
    message.chars().take(MAX_ERROR_CHARS).collect()
}

pub(super) fn mix(value: u64) -> u64 {
    let first = (value ^ value.wrapping_shr(30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let second = (first ^ first.wrapping_shr(27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    second ^ second.wrapping_shr(31)
}

#[cfg(test)]
mod transitions;

#[cfg(test)]
mod replay;
