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
        let (result, hedge) = if self.hedging {
            let hedged = tokio::select! {
                biased;
                () = self.cancellation.cancelled() => Hedged::alone(Err(ApiError::Cancelled)),
                () = bucket.rejected.cancelled() => Hedged::alone(Err(bucket.rejection_error())),
                outcome = timeout(limit, self.raced(bucket, policy, operation)) => {
                    outcome.unwrap_or_else(|_| Hedged::alone(Err(ApiError::Timeout)))
                }
            };
            (hedged.result, hedged.hedge)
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
            (result, None)
        };
        if let Some(timing) = attempt_timing {
            timing.finish(result.is_ok());
        }

        self.feedback(bucket, &result, policy, epoch, service_epoch)?;
        // A throttled hedge still tells the send gate that AWS pushed back, so
        // its pressure is not hidden behind a primary that happened to succeed.
        if let Some((hedge_result, hedge_permit)) = hedge
            && matches!(hedge_result, Err(ApiError::Throttled(_)))
        {
            self.feedback(
                bucket,
                &hedge_result,
                policy,
                hedge_permit.epoch(),
                hedge_permit.service_epoch(),
            )?;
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
        if !self.may_hedge(bucket) {
            let result = primary.await;
            self.observe_attempt(started.elapsed(), &result);
            return Hedged::alone(result);
        }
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
                    let result = primary.await;
                    self.observe_attempt(started.elapsed(), &result);
                    return Hedged::alone(result);
                }
            },
        };
        increment(&self.counters.attempts);
        increment(&self.counters.hedges);
        let hedge = operation();
        tokio::pin!(hedge);
        let (primary_first, first) = tokio::select! {
            biased;
            result = &mut primary => (true, result),
            result = &mut hedge => (false, result),
        };
        let (result, hedge_result) = match (primary_first, first) {
            (true, Ok(value)) => (Ok(value), None),
            (true, Err(primary_error)) => match hedge.await {
                Ok(value) => (Ok(value), Some(Ok(()))),
                Err(hedge_error) => (Err(primary_error), Some(Err(hedge_error))),
            },
            (false, Ok(value)) => (Ok(value), Some(Ok(()))),
            (false, Err(hedge_error)) => match primary.await {
                Ok(value) => (Ok(value), Some(Err(hedge_error))),
                Err(primary_error) => (Err(primary_error), Some(Err(hedge_error))),
            },
        };
        self.observe_attempt(started.elapsed(), &result);
        Hedged {
            result,
            hedge: hedge_result.map(|outcome| (outcome, hedge_permit)),
        }
    }

    fn may_hedge(&self, bucket: &Bucket) -> bool {
        let hedges = self.counters.hedges.load(Ordering::Relaxed);
        let attempts = self.counters.attempts.load(Ordering::Relaxed);
        hedges.saturating_mul(100) < attempts
            && !bucket.concurrency.throttled()
            && bucket.cooldown_elapsed(Instant::now())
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
}

impl<T> Hedged<'_, T> {
    fn alone(result: Result<T, ApiError>) -> Self {
        Self {
            result,
            hedge: None,
        }
    }
}

pub(super) fn retryable(error: &ApiError) -> bool {
    retry_kind(error).is_some()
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
