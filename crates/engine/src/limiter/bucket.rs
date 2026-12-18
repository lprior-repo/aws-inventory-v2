use super::*;

#[derive(Debug)]
pub(super) struct Bucket {
    pub(super) concurrency: AdaptiveConcurrency,
    pub(super) service_concurrency: Option<Arc<AdaptiveConcurrency>>,
    pub(super) state: Mutex<PacingState>,
    pub(super) dispatch: std::sync::OnceLock<Arc<tokio::sync::Mutex<()>>>,
    pub(super) details: tokio::sync::Mutex<()>,
    pub(super) turn: tokio::sync::Mutex<()>,
    pub(super) rejected: CancellationToken,
    requests: AtomicU64,
    longest_retry_chain_ms: AtomicU64,
    throttles: AtomicU64,
    peak_in_flight: AtomicU64,
    in_flight_at_first_throttle: Mutex<Option<u64>>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Idle {
    pub(super) last_used: Option<Instant>,
}

impl Bucket {
    pub(super) fn restart_job(&mut self) -> Result<(), ApiError> {
        let rejected = self
            .state
            .get_mut()
            .map_err(|_| poisoned_pacing())?
            .rejected
            .take()
            .is_some();
        if rejected {
            self.rejected = CancellationToken::new();
        }
        self.requests.store(0, Ordering::Relaxed);
        self.longest_retry_chain_ms.store(0, Ordering::Relaxed);
        self.throttles.store(0, Ordering::Relaxed);
        self.peak_in_flight.store(0, Ordering::Relaxed);
        *self
            .in_flight_at_first_throttle
            .get_mut()
            .map_err(|_| poisoned_pacing())? = None;
        self.concurrency.reset_successes();
        Ok(())
    }

    pub(super) fn new(
        target: Option<usize>,
        prior: Option<BucketLimit>,
        service_concurrency: Option<Arc<AdaptiveConcurrency>>,
    ) -> Self {
        let requests = prior.as_ref().map_or(0, |limit| limit.requests);
        let throttles = prior.as_ref().map_or(0, |limit| limit.throttles);
        let peak_in_flight = prior.as_ref().map_or(0, |limit| limit.peak_in_flight);
        let first_throttle = prior
            .as_ref()
            .and_then(|limit| limit.in_flight_at_first_throttle);
        Self {
            concurrency: AdaptiveConcurrency::new(target),
            service_concurrency,
            state: Mutex::new(PacingState::default()),
            dispatch: Default::default(),
            details: tokio::sync::Mutex::new(()),
            turn: tokio::sync::Mutex::new(()),
            rejected: CancellationToken::new(),
            requests: AtomicU64::new(requests),
            longest_retry_chain_ms: AtomicU64::new(
                prior
                    .as_ref()
                    .map_or(0, |limit| limit.longest_retry_chain_ms),
            ),
            throttles: AtomicU64::new(throttles),
            peak_in_flight: AtomicU64::new(peak_in_flight),
            in_flight_at_first_throttle: Mutex::new(first_throttle),
        }
    }

    pub(super) fn due_at(&self) -> Result<Option<Instant>, ApiError> {
        self.state.lock().map_err(|_| poisoned_pacing())?.due_at()
    }

    pub(super) fn next_start(&self, policy: AdmissionPolicy) -> Result<Option<Instant>, ApiError> {
        let state = self.state.lock().map_err(|_| poisoned_pacing())?;
        let cooldown = state.due_at()?;
        if !policy.pace_from_start && !self.concurrency.throttled() {
            return Ok(cooldown);
        }
        let spacing = match policy.throttle_spacing {
            Some(interval) if policy.pace_from_start => interval,
            Some(interval) => interval.max(state.spacing),
            None => state.spacing,
        };
        let paced = state.last_start.and_then(|last| last.checked_add(spacing));
        Ok(cooldown.max(paced))
    }

    pub(super) fn idle(&self, now: Instant) -> Option<Idle> {
        let state = self.state.lock().ok()?;
        match state.due_at() {
            Ok(due) if due.is_none_or(|due| due <= now) => Some(Idle {
                last_used: state.last_start,
            }),
            Ok(_) | Err(_) => None,
        }
    }

    pub(super) fn cooldown_elapsed(&self, now: Instant) -> bool {
        self.state
            .lock()
            .is_ok_and(|state| state.cooldown_until.is_none_or(|due| due <= now))
    }

    pub(super) fn start(&self, now: Instant, scheduled: Option<Instant>) -> Result<(), ApiError> {
        let mut state = self.state.lock().map_err(|_| poisoned_pacing())?;
        if state.due_at()?.is_some_and(|due| due > now) {
            return Err(ApiError::Exhausted(
                "bucket cooldown changed during admission".into(),
            ));
        }
        state.last_start = Some(match scheduled {
            Some(due) if now.saturating_duration_since(due) <= Duration::from_millis(2) => {
                due.min(now)
            }
            _ => now,
        });
        increment(&self.requests);
        self.peak_in_flight
            .fetch_max(gauge(self.concurrency.in_flight()), Ordering::Relaxed);
        Ok(())
    }

    pub(super) fn feedback<T>(
        &self,
        result: &Result<T, ApiError>,
        counters: &Counters,
        policy: AdmissionPolicy,
        epoch: u64,
    ) -> Result<(), ApiError> {
        let throttled = result.as_ref().err().and_then(retry_kind) == Some(RetryKind::Throttled);
        if result.is_ok() {
            self.concurrency.success();
        } else if throttled {
            increment(&self.throttles);
            let mut first = self
                .in_flight_at_first_throttle
                .lock()
                .map_err(|_| poisoned_pacing())?;
            if first.is_none() {
                *first = Some(gauge(self.concurrency.in_flight()));
                increment(&counters.throttled_buckets);
            }
            self.concurrency.throttle(epoch);
        } else {
            self.concurrency.reset_successes();
        }
        let hint = matches!(result, Err(ApiError::RetryAfter { .. }));
        let adjust = !policy.pace_from_start || policy.throttle_spacing.is_none();
        if !hint && !throttled && !(result.is_ok() && adjust && self.concurrency.throttled()) {
            return Ok(());
        }
        let mut state = self.state.lock().map_err(|_| poisoned_pacing())?;
        if throttled && epoch == state.pressure_epoch {
            state.pressure_epoch = epoch.wrapping_add(1);
            if adjust {
                state.back_off(policy.throttle_spacing);
            }
        } else if result.is_ok() && adjust {
            state.spacing = if policy.throttle_spacing.is_some() {
                Duration::ZERO
            } else {
                state
                    .spacing
                    .saturating_sub(state.spacing.checked_div(16).unwrap_or_default())
            };
        }
        if !hint {
            return Ok(());
        }
        let outcome = state.feedback(result, Instant::now());
        if matches!(outcome, Err(ApiError::RetryAfterRejected(_))) {
            self.rejected.cancel();
        }
        outcome
    }

    pub(super) fn record_retry_chain(&self, elapsed: Duration) {
        self.longest_retry_chain_ms
            .fetch_max(millis(elapsed), Ordering::Relaxed);
    }

    pub(super) fn observation(&self, bucket: &str) -> BucketLimit {
        BucketLimit {
            bucket: bucket.to_owned(),
            cooldown_remaining_ms: self
                .state
                .lock()
                .ok()
                .and_then(|state| state.cooldown_until)
                .map_or(0, |until| {
                    millis(until.saturating_duration_since(Instant::now()))
                }),
            longest_retry_chain_ms: self.longest_retry_chain_ms.load(Ordering::Relaxed),
            requests: self.requests.load(Ordering::Relaxed),
            throttles: self.throttles.load(Ordering::Relaxed),
            peak_in_flight: self.peak_in_flight.load(Ordering::Relaxed),
            in_flight_at_first_throttle: self
                .in_flight_at_first_throttle
                .lock()
                .map_or(None, |value| *value),
            concurrency_target: self
                .concurrency
                .target()
                .and_then(|target| u64::try_from(target).ok()),
        }
    }

    pub(super) fn rejection_error(&self) -> ApiError {
        match self.state.lock() {
            Ok(state) => state.rejected.map_or_else(
                || ApiError::Permanent("missing bucket rejection cause".into()),
                RejectedHint::error,
            ),
            Err(_) => poisoned_pacing(),
        }
    }
}

pub(super) fn poisoned_pacing() -> ApiError {
    ApiError::Permanent("bucket pacing state poisoned".into())
}

pub(super) fn millis(delay: Duration) -> u64 {
    u64::try_from(delay.as_millis()).unwrap_or(u64::MAX)
}
