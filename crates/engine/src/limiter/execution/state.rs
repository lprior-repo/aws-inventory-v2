use super::{
    ApiError, ExecutorConfig, MAX_THROTTLE_BACKOFF_MS, MAX_THROTTLE_RETRIES, RetryKind, exhausted,
    retry_kind,
};

#[derive(Default)]
pub(super) struct RetryState {
    attempts: u32,
    throttles: u32,
    timeouts: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Backoff {
    pub(super) index: u32,
    pub(super) ceiling_ms: u64,
}

impl RetryState {
    pub(super) fn ordinal(&self) -> u32 {
        self.attempts.saturating_add(self.throttles)
    }

    pub(super) fn failure(
        &mut self,
        error: ApiError,
        config: ExecutorConfig,
    ) -> Result<Backoff, ApiError> {
        match retry_kind(&error) {
            None => Err(error),
            Some(RetryKind::Throttled) => {
                if self.throttles >= MAX_THROTTLE_RETRIES {
                    return Err(exhausted(error));
                }
                let index = self.throttles;
                self.throttles = self.throttles.saturating_add(1);
                Ok(Backoff {
                    index,
                    ceiling_ms: config.max_backoff_ms.min(MAX_THROTTLE_BACKOFF_MS),
                })
            }
            Some(kind) => {
                let index = self.attempts;
                self.attempts = self.attempts.saturating_add(1);
                if kind == RetryKind::Timeout {
                    self.timeouts = self.timeouts.saturating_add(1);
                }
                if self.attempts >= config.max_attempts || self.timeouts >= 2 {
                    return Err(exhausted(error));
                }
                Ok(Backoff {
                    index,
                    ceiling_ms: config.max_backoff_ms,
                })
            }
        }
    }
}
