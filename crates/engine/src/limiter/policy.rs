use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct ExecutorConfig {
    pub max_attempts: u32,
    pub attempt_timeout_ms: u64,
    pub max_backoff_ms: u64,
}

/// Throttle retries use a short client backoff; server Retry-After pacing is separate.
///
/// Full jitter draws each sleep from `0..=min(100 << attempt, cap)`. With the
/// eight throttle retries a chain that AWS throttles on every call sleeps at
/// most 100+200+400+800+4*cap. A 3 s cap let one such chain hold a sweep open
/// for 12 s of sleeping alone; 1.2 s bounds it at 6.3 s. Admission still
/// honors bucket cooldowns and the AIMD target, so this only shortens the
/// client's own guess between attempts.
pub(super) const MAX_THROTTLE_BACKOFF_MS: u64 = 1_200;

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            attempt_timeout_ms: 30_000,
            max_backoff_ms: 30_000,
        }
    }
}

impl ExecutorConfig {
    pub(super) fn validate(self) -> Result<Self, ApiError> {
        if !(1..=MAX_ATTEMPTS).contains(&self.max_attempts) {
            return Err(ApiError::InvalidConfig("attempts must be in 1..=10".into()));
        }
        if !(1..=MAX_DURATION_MS).contains(&self.attempt_timeout_ms)
            || !(1..=MAX_DURATION_MS).contains(&self.max_backoff_ms)
        {
            return Err(ApiError::InvalidConfig(
                "timeout and backoff must be in 1..=300000 milliseconds".into(),
            ));
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct ServiceWindowLimit {
    pub concurrency_target: usize,
    pub in_flight: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BucketLimit {
    /// Quota bucket key as passed to `ApiExecutor::execute`.
    pub bucket: String,
    /// Attempts started for this bucket.
    pub requests: u64,
    /// Throttle responses observed for this bucket.
    pub throttles: u64,
    /// Maximum simultaneous attempts observed for this bucket.
    pub peak_in_flight: u64,
    /// Concurrent attempts observed when AWS first throttled this bucket.
    pub in_flight_at_first_throttle: Option<u64>,
    /// Current AIMD target; `None` means the bucket has never been throttled.
    pub concurrency_target: Option<u64>,
    /// Time until this bucket's shared server cooldown elapses, at observation.
    pub cooldown_remaining_ms: u64,
    /// Longest observed wall time from a retryable failure to the end of its
    /// request, including admission and later attempts. Overlapping waits count once.
    pub longest_retry_chain_ms: u64,
}

pub(super) fn validate_key(key: &str) -> Result<(), ApiError> {
    if key.is_empty() || key.len() > MAX_BUCKET_KEY_BYTES {
        return Err(ApiError::InvalidConfig(
            "bucket key must be 1..=512 bytes".into(),
        ));
    }
    Ok(())
}

impl AdmissionPolicy {
    pub(super) fn adjustable(self) -> bool {
        !self.pace_from_start || self.throttle_spacing.is_none()
    }
}
