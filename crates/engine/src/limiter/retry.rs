use super::*;

impl ApiExecutor {
    pub(super) async fn attempt<T, F, Fut>(
        &self,
        bucket: &Bucket,
        policy: AdmissionPolicy,
        attempt: u32,
        operation: &mut F,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let started =
            tracing::enabled!(target: "inventory_sched", tracing::Level::TRACE).then(Instant::now);
        let permit = self.admit(bucket, policy).await?;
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
        let result = tokio::select! {
            biased;
            () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
            () = bucket.rejected.cancelled() => Err(bucket.rejection_error()),
            outcome = timeout(Duration::from_millis(self.config.attempt_timeout_ms), async {
                operation().await
            }) => match outcome {
                Ok(result) => result,
                Err(_) => Err(ApiError::Timeout),
            },
        };

        self.feedback(bucket, &result, policy, epoch, service_epoch)?;
        result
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
        tokio::select! {
            biased;
            () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
            () = bucket.rejected.cancelled() => Err(bucket.rejection_error()),
            () = sleep(Duration::from_millis(milliseconds)) => Ok(()),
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
