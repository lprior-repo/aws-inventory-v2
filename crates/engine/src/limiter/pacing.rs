use super::{ApiError, Duration, Instant, MAX_RETRY_AFTER_MS, RetryAfter};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(super) enum RejectedHint {
    Invalid,
    Excessive,
}

impl RejectedHint {
    pub(super) fn detail(self) -> &'static str {
        match self {
            Self::Invalid => "invalid server retry hint",
            Self::Excessive => {
                "server retry delay exceeds 300000 milliseconds or the monotonic clock range"
            }
        }
    }

    pub(super) fn error(self) -> ApiError {
        ApiError::RetryAfterRejected(self.detail().into())
    }
}

#[derive(Debug, Default)]
pub(super) struct PacingState {
    pub(super) last_start: Option<Instant>,
    pub(super) spacing: Duration,
    pub(super) pressure_epoch: u64,
    pub(super) cooldown_until: Option<Instant>,
    pub(super) rejected: Option<RejectedHint>,
}

impl PacingState {
    pub(super) fn due_at(&self) -> Result<Option<Instant>, ApiError> {
        if let Some(rejected) = self.rejected {
            return Err(rejected.error());
        }
        Ok(self.cooldown_until)
    }

    pub(super) fn back_off(&mut self, interval: Option<Duration>) {
        self.spacing = match interval {
            Some(base) => self
                .spacing
                .saturating_mul(2)
                .clamp(base, base.saturating_mul(8)),
            None => self
                .spacing
                .saturating_add(self.spacing.checked_div(2).unwrap_or_default())
                .clamp(Duration::from_millis(2), Duration::from_secs(1)),
        };
    }

    pub(super) fn apply_hint(&mut self, hint: RetryAfter, now: Instant) {
        let delay = match hint {
            RetryAfter::Delay(delay) => delay.min(Duration::from_millis(MAX_RETRY_AFTER_MS)),
            RetryAfter::Excessive => Duration::from_millis(MAX_RETRY_AFTER_MS),
            RetryAfter::Invalid => return,
        };
        let Some(deadline) = now.checked_add(delay) else {
            return;
        };
        self.cooldown_until = self.cooldown_until.max(Some(deadline));
    }

    pub(super) fn feedback<T>(
        &mut self,
        result: &Result<T, ApiError>,
        now: Instant,
    ) -> Result<(), ApiError> {
        if let Err(ApiError::RetryAfter { retry_after, .. }) = result {
            self.apply_hint(*retry_after, now);
        }
        Ok(())
    }
}
