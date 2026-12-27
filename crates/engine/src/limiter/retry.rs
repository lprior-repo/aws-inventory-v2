use super::*;

impl ApiExecutor {
    pub(super) async fn attempt<T, F, Fut>(
        &self,
        bucket: &Bucket,
        policy: AdmissionPolicy,
        attempt: u32,
        operation: &mut F,
        observer: Option<&dyn ExecutionTimingObserver>,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let started =
            tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE).then(Instant::now);
        let admission = TimingSample::new(observer, TimingPhase::Admission);
        let permit = self.admit(bucket, policy).await?;
        drop(admission);
        if let Some(started) = started {
            tracing::trace!(target: "inventory_sched", kind = "api_admission",
                class = ?policy.class, attempt, waited_us = started.elapsed().as_micros());
        }
        let epoch = permit.epoch();
        let service_epoch = permit.service_epoch();
        increment(&self.counters.attempts);
        if attempt > 0 {
            increment(&self.counters.retries);
        }
        let attempt_timing = TimingSample::new(observer, TimingPhase::Attempt);
        let limit = Duration::from_millis(self.config.attempt_timeout_ms);
        let (result, hedge, primary_error) = if self.hedging {
            let hedged = tokio::select! {
                biased;
                () = self.cancellation.cancelled() => Hedged::alone(Err(ApiError::Cancelled)),
                () = bucket.rejected.cancelled() => Hedged::alone(Err(bucket.rejection_error())),
                outcome = timeout(limit, self.raced(bucket, policy, operation)) => {
                    outcome.unwrap_or_else(|_| Hedged::alone(Err(ApiError::Timeout)))
                }
            };
            (hedged.result, hedged.hedge, hedged.primary_error)
        } else {
            let result = tokio::select! {
                biased;
                () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
                () = bucket.rejected.cancelled() => Err(bucket.rejection_error()),
                outcome = timeout(limit, async { operation().await }) => match outcome {
                    Ok(result) => result,
                    Err(_) => Err(ApiError::Timeout),
                },
            };
            (result, None, None)
        };
        if let Some(timing) = attempt_timing {
            timing.finish(result.is_ok());
        }

        self.feedback(bucket, &result, policy, epoch, service_epoch)?;
        if let Some(primary_error) = primary_error
            && carries_pressure(&primary_error)
        {
            let primary_result: Result<(), ApiError> = Err(primary_error);
            let pressure = self.feedback(bucket, &primary_result, policy, epoch, service_epoch);
            if result.is_err() {
                pressure?;
            }
        }
        // A throttled hedge, or one carrying a server retry directive, still
        // tells the send gate that AWS pushed back, so its pressure is not
        // hidden behind a primary that happened to succeed.
        if let Some((hedge_result, hedge_permit)) = hedge
            && hedge_result.as_ref().err().is_some_and(carries_pressure)
        {
            let pressure = self.feedback(
                bucket,
                &hedge_result,
                policy,
                hedge_permit.epoch(),
                hedge_permit.service_epoch(),
            );
            if result.is_err() {
                pressure?;
            }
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
        policy: AdmissionPolicy,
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
        let (primary_first, first) = tokio::select! {
            biased;
            result = &mut primary => (true, result),
            result = &mut hedge => (false, result),
        };
        let (result, hedge_result, primary_error) = match (primary_first, first) {
            (true, Ok(value)) => (Ok(value), None, None),
            (true, Err(primary_error)) => match hedge.await {
                Ok(value) => (Ok(value), Some(Ok(())), Some(primary_error)),
                Err(hedge_error) => (Err(primary_error), Some(Err(hedge_error)), None),
            },
            (false, Ok(value)) => (Ok(value), Some(Ok(())), None),
            (false, Err(hedge_error)) => match primary.await {
                Ok(value) => (Ok(value), Some(Err(hedge_error)), None),
                Err(primary_error) => (Err(primary_error), Some(Err(hedge_error)), None),
            },
        };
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
        p99.saturating_add(p99.checked_div(2).unwrap_or_default())
    }

    /// Tracks a rough p99 of successful attempt latency: each slower success
    /// moves it up by about 99/6400 of itself, each faster one down by 1/6400.
    fn observe_attempt<T>(&self, elapsed: Duration, result: &Result<T, ApiError>) {
        if result.is_err() {
            return;
        }
        let observed = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let current = self.p99_ms.load(Ordering::Relaxed);
        let updated = if observed > current {
            current.saturating_add(
                current
                    .saturating_mul(99)
                    .checked_div(HEDGE_P99_SCALE)
                    .unwrap_or_default(),
            )
        } else {
            current.saturating_sub(
                current
                    .checked_div(HEDGE_P99_SCALE)
                    .unwrap_or_default()
                    .max(1),
            )
        };
        let ceiling = self.config.attempt_timeout_ms.max(HEDGE_P99_FLOOR_MS);
        self.p99_ms.store(
            updated.clamp(HEDGE_P99_FLOOR_MS, ceiling),
            Ordering::Relaxed,
        );
    }

    pub(super) fn feedback<T>(
        &self,
        bucket: &Bucket,
        result: &Result<T, ApiError>,
        policy: AdmissionPolicy,
        epoch: u64,
        service_epoch: Option<u64>,
    ) -> Result<(), ApiError> {
        match result.as_ref().err().and_then(retry_kind) {
            Some(RetryKind::Throttled) => {
                increment(&self.counters.throttles);
            }
            Some(RetryKind::Timeout) => {
                increment(&self.counters.timeouts);
            }
            Some(RetryKind::Transient) | None => {}
        }
        if let (Some(window), Some(service_epoch)) =
            (bucket.service_concurrency.as_deref(), service_epoch)
        {
            match result.as_ref().err().and_then(retry_kind) {
                Some(RetryKind::Throttled) => window.throttle(service_epoch),
                _ if result.is_ok() => window.success(),
                _ => window.reset_successes(),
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
        nonce: u64,
        attempt: u32,
        backoff_ceiling_ms: u64,
        observer: Option<&dyn ExecutionTimingObserver>,
    ) -> Result<(), ApiError> {
        let cap = BASE_BACKOFF_MS
            .saturating_mul(2_u64.saturating_pow(attempt))
            .min(backoff_ceiling_ms);
        let random = mix(self.jitter_seed ^ nonce ^ u64::from(attempt).rotate_left(32));
        let milliseconds = random
            .checked_rem(cap.saturating_add(1))
            .ok_or_else(|| ApiError::Permanent("zero internal backoff range".into()))?;
        if tracing::enabled!(tracing::Level::DEBUG) {
            let remaining = bucket.due_at().ok().flatten().map_or(0, |deadline| {
                millis(deadline.saturating_duration_since(Instant::now()))
            });
            tracing::debug!(
                bucket = key,
                retry_wait_remaining_ms = remaining.max(milliseconds),
                "earliest possible retry before another admission check"
            );
        }
        let retry_sleep = TimingSample::new(observer, TimingPhase::RetrySleep);
        let result = tokio::select! {
            biased;
            () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
            () = bucket.rejected.cancelled() => Err(bucket.rejection_error()),
            () = sleep(Duration::from_millis(milliseconds)) => Ok(()),
        };
        drop(retry_sleep);
        result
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
    loop {
        if hedges.saturating_mul(100) >= attempts {
            return None;
        }
        match counters.hedges.compare_exchange_weak(
            hedges,
            hedges.saturating_add(1),
            Ordering::AcqRel,
            Ordering::Relaxed,
        ) {
            Ok(_) => {
                return Some(HedgeReservation {
                    hedges: &counters.hedges,
                    committed: false,
                });
            }
            Err(actual) => hedges = actual,
        }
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
    async fn a_rejected_retry_hint_on_either_racer_keeps_the_successful_response()
    -> Result<(), ApiError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        for (failing_call, primary_ms, hedge_ms) in [(1, 3_100, 1), (0, 3_050, 100)] {
            let executor = ApiExecutor::new(ExecutorConfig {
                max_attempts: 1,
                attempt_timeout_ms: 5_000,
                max_backoff_ms: 1,
            })?
            .with_hedging();
            let calls = AtomicUsize::new(0);
            let result = executor
                .execute("hedged-rejected-hint", || {
                    let call = calls.fetch_add(1, Ordering::Relaxed);
                    async move {
                        let delay = if call == 0 { primary_ms } else { hedge_ms };
                        sleep(Duration::from_millis(delay)).await;
                        if call == failing_call {
                            Err::<u64, _>(ApiError::RetryAfter {
                                kind: RetryKind::Throttled,
                                message: "slow down".into(),
                                retry_after: RetryAfter::Invalid,
                            })
                        } else {
                            Ok(7_u64)
                        }
                    }
                })
                .await?;
            assert_eq!(result, 7);
            assert_eq!(calls.load(Ordering::Relaxed), 2);
            assert_eq!(executor.stats().rejected_retry_hints, 1);
        }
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
                let counters = Arc::clone(&counters);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    let reservation = reserve_hedge_slot(&counters);
                    barrier.wait();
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

pub(super) fn retryable(error: &ApiError) -> bool {
    retry_kind(error).is_some()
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
        _ => None,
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
        other => return other,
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
