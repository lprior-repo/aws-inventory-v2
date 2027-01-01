use super::{
    AdmissionPolicy, ApiError, MAX_ATTEMPTS, MAX_BUCKET_KEY_BYTES, MAX_DURATION_MS, Serialize,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct ExecutorConfig {
    pub max_attempts: u32,
    pub attempt_timeout_ms: u64,
    pub max_backoff_ms: u64,
}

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
    pub bucket: String,
    pub requests: u64,
    pub throttles: u64,
    pub peak_in_flight: u64,
    pub in_flight_at_first_throttle: Option<u64>,
    pub concurrency_target: Option<u64>,
    pub cooldown_remaining_ms: u64,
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
