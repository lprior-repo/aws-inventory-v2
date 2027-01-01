use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::adaptive::AdaptiveConcurrency;
use super::pacing::{PacingState, RejectedHint};
use super::retry::retry_kind;
use super::stats::{Counters, gauge, increment};
use super::{AdmissionPolicy, ApiError, BucketLimit, RetryKind};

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
        let (requests, throttles, peak_in_flight, first_throttle, longest_chain) =
            prior.map_or((0, 0, 0, None, 0), |limit| {
                (
                    limit.requests,
                    limit.throttles,
                    limit.peak_in_flight,
                    limit.in_flight_at_first_throttle,
                    limit.longest_retry_chain_ms,
                )
            });
        Self {
            concurrency: AdaptiveConcurrency::new(target),
            service_concurrency,
            state: Mutex::new(PacingState::default()),
            dispatch: Default::default(),
            details: tokio::sync::Mutex::new(()),
            turn: tokio::sync::Mutex::new(()),
            rejected: CancellationToken::new(),
            requests: AtomicU64::new(requests),
            longest_retry_chain_ms: AtomicU64::new(longest_chain),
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
        if state.last_start.is_none() || state.rejected.is_some() {
            return state.due_at();
        }
        state.next_start(
            policy,
            policy.pace_from_start || self.concurrency.throttled(),
        )
    }

    pub(super) fn idle(&self, now: Instant) -> Option<Idle> {
        let state = self.state.lock().ok()?;
        state.idle(now)
    }

    pub(super) fn cooldown_elapsed(&self, now: Instant) -> bool {
        self.state
            .lock()
            .is_ok_and(|state| state.cooldown_until.is_none_or(|due| due <= now))
    }

    pub(super) fn start(&self, now: Instant, scheduled: Option<Instant>) -> Result<(), ApiError> {
        let mut state = self.state.lock().map_err(|_| poisoned_pacing())?;
        state.admit_start(now, scheduled)?;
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
        self.record_outcome(result, counters, throttled, epoch)?;
        let hint = matches!(result, Err(ApiError::RetryAfter { .. }));
        let adjust = policy.adjustable();
        if !hint && !throttled && !(result.is_ok() && adjust && self.concurrency.throttled()) {
            return Ok(());
        }
        let mut state = self.state.lock().map_err(|_| poisoned_pacing())?;
        state.apply_pressure(policy, epoch, throttled, result.is_ok());
        if !hint {
            return Ok(());
        }
        self.apply_hint(result, &mut state)
    }

    fn record_outcome<T>(
        &self,
        result: &Result<T, ApiError>,
        counters: &Counters,
        throttled: bool,
        epoch: u64,
    ) -> Result<(), ApiError> {
        if result.is_ok() {
            self.concurrency.success();
            return Ok(());
        }
        if !throttled {
            self.concurrency.reset_successes();
            return Ok(());
        }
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
        Ok(())
    }

    fn apply_hint<T>(
        &self,
        result: &Result<T, ApiError>,
        state: &mut PacingState,
    ) -> Result<(), ApiError> {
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
                .map_or(0, |until| super::stats::remaining_ms(until, Instant::now())),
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
        let state = match self.state.lock() {
            Ok(state) => state,
            Err(_) => return poisoned_pacing(),
        };
        state.rejected.map_or_else(
            || ApiError::Permanent("missing bucket rejection cause".into()),
            RejectedHint::error,
        )
    }
}

pub(super) fn poisoned_pacing() -> ApiError {
    ApiError::Permanent("bucket pacing state poisoned".into())
}

pub(super) fn millis(delay: Duration) -> u64 {
    u64::try_from(delay.as_millis()).unwrap_or(u64::MAX)
}

impl PacingState {
    fn next_start(
        &self,
        policy: AdmissionPolicy,
        paced: bool,
    ) -> Result<Option<Instant>, ApiError> {
        let cooldown = self.due_at()?;
        if !paced {
            return Ok(cooldown);
        }
        let spacing = match policy.throttle_spacing {
            Some(interval) if policy.pace_from_start => interval,
            Some(interval) => interval.max(self.spacing),
            None => self.spacing,
        };
        let spacing_deadline = self.last_start.and_then(|last| last.checked_add(spacing));
        Ok(cooldown.max(spacing_deadline))
    }

    fn idle(&self, now: Instant) -> Option<Idle> {
        match self.due_at() {
            Ok(deadline) if deadline.is_none_or(|due| due <= now) => Some(Idle {
                last_used: self.last_start,
            }),
            Ok(_) | Err(_) => None,
        }
    }

    fn admit_start(&mut self, now: Instant, scheduled: Option<Instant>) -> Result<(), ApiError> {
        if self.due_at()?.is_some_and(|due| due > now) {
            return Err(ApiError::Exhausted(
                "bucket cooldown changed during admission".into(),
            ));
        }
        self.last_start = Some(match scheduled {
            Some(due) if now.saturating_duration_since(due) <= Duration::from_millis(2) => {
                due.min(now)
            }
            _ => now,
        });
        Ok(())
    }

    fn apply_pressure(
        &mut self,
        policy: AdmissionPolicy,
        epoch: u64,
        throttled: bool,
        success: bool,
    ) {
        if throttled && epoch == self.pressure_epoch {
            self.pressure_epoch = epoch.wrapping_add(1);
            if policy.adjustable() {
                self.back_off(policy.throttle_spacing);
            }
            return;
        }
        if success && policy.adjustable() {
            self.spacing = if policy.throttle_spacing.is_some() {
                Duration::ZERO
            } else {
                self.spacing
                    .saturating_sub(self.spacing.checked_div(16).unwrap_or_default())
            };
        }
    }
}

#[cfg(test)]
mod quota_core {
    use super::{
        AdmissionPolicy, ApiError, Bucket, Duration, Instant, PacingState, RejectedHint,
        poisoned_pacing,
    };
    use proptest::{prop_assert_eq, proptest};

    #[test]
    fn restart_clears_job_metrics_and_rejection_but_preserves_cooldown() -> Result<(), ApiError> {
        let bucket = Bucket::new(Some(3), None, None);
        let baseline = bucket.observation("test");
        let mut prior = baseline.clone();
        prior.requests = 8;
        prior.throttles = 2;
        prior.peak_in_flight = 3;
        prior.in_flight_at_first_throttle = Some(2);
        prior.longest_retry_chain_ms = 41;
        let mut resumed = Bucket::new(Some(3), Some(prior.clone()), None);
        assert_eq!(resumed.observation("test"), prior);
        let deadline = Instant::now();
        let state = resumed.state.get_mut().map_err(|_| poisoned_pacing())?;
        state.cooldown_until = Some(deadline);
        state.rejected = Some(RejectedHint::Invalid);
        let old_token = resumed.rejected.clone();
        old_token.cancel();
        assert!(resumed.next_start(AdmissionPolicy::default()).is_err());
        resumed.restart_job()?;
        assert!(old_token.is_cancelled());
        assert!(!resumed.rejected.is_cancelled());
        assert_eq!(resumed.due_at()?, Some(deadline));
        assert_eq!(resumed.observation("test"), baseline);
        Ok(())
    }

    #[test]
    fn only_admitted_starts_count_and_keep_nearby_schedule() -> Result<(), ApiError> {
        let mut bucket = Bucket::new(None, None, None);
        let now = Instant::now();
        let deadline = now + Duration::from_millis(1);
        bucket
            .state
            .get_mut()
            .map_err(|_| poisoned_pacing())?
            .cooldown_until = Some(deadline);
        assert!(matches!(
            bucket.start(now, None),
            Err(ApiError::Exhausted(_))
        ));
        assert_eq!(bucket.observation("test").requests, 0);
        assert_eq!(bucket.idle(deadline).and_then(|idle| idle.last_used), None);
        for (lag, expected) in [(2, 0), (3, 3)] {
            let actual = deadline + Duration::from_millis(lag);
            bucket.start(actual, Some(deadline))?;
            assert_eq!(
                bucket.idle(actual).and_then(|idle| idle.last_used),
                Some(deadline + Duration::from_millis(expected))
            );
        }
        assert_eq!(bucket.observation("test").requests, 2);
        Ok(())
    }

    #[test]
    fn pressure_applies_once_per_epoch() {
        let mut state = PacingState::default();
        let policy = AdmissionPolicy::default();
        state.apply_pressure(policy, 0, true, false);
        state.apply_pressure(policy, 0, true, false);
        assert_eq!(state.spacing, Duration::from_millis(2));
        assert_eq!(state.pressure_epoch, 1);
        state.apply_pressure(policy, 1, true, false);
        assert_eq!(state.spacing, Duration::from_millis(3));
    }

    proptest! {
        #[test]
        fn cooldown_blocks_admission_and_eviction(delay in 0..1000u64, spacing in 0..1000u64, elapsed in 0..1000u64) {
            let base = Instant::now();
            let at = |ms| base.checked_add(Duration::from_millis(ms));
            let now = at(elapsed).unwrap_or(base);
            let mut state = PacingState {
                last_start: Some(base),
                spacing: Duration::from_millis(spacing),
                cooldown_until: at(delay),
                ..Default::default()
            };
            prop_assert_eq!(state.next_start(AdmissionPolicy::default(), true), Ok(at(delay.max(spacing))));
            prop_assert_eq!(state.idle(now).is_some(), elapsed >= delay);
            prop_assert_eq!(state.admit_start(now, None).is_ok(), elapsed >= delay);
            prop_assert_eq!(state.last_start, Some(if elapsed >= delay { now } else { base }));
        }
    }
}

#[cfg(test)]
mod invariant_tests;
