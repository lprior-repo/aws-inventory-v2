use super::CredentialError;
use aws_config::timeout::TimeoutConfig;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct CredentialCacheOptions {
    pub configuration_timeout: Duration,
    pub resolve_timeout: Duration,
    pub refresh_before_expiry: Duration,
    pub non_expiring_ttl: Duration,
    pub failure_backoff: Duration,
    pub max_refresh_waiters: usize,
}

impl Default for CredentialCacheOptions {
    fn default() -> Self {
        Self {
            configuration_timeout: Duration::from_secs(30),
            resolve_timeout: Duration::from_secs(30),
            refresh_before_expiry: Duration::from_secs(60),
            non_expiring_ttl: Duration::from_secs(300),
            failure_backoff: Duration::from_secs(1),
            max_refresh_waiters: 64,
        }
    }
}

impl CredentialCacheOptions {
    pub fn validate(&self) -> Result<(), CredentialError> {
        let timeouts = [self.configuration_timeout, self.resolve_timeout];
        if timeouts.iter().any(|value| !bounded(*value, 120))
            || self.refresh_before_expiry > Duration::from_secs(900)
            || !bounded(self.non_expiring_ttl, 86_400)
            || !bounded(self.failure_backoff, 60)
            || !(1..=1_024).contains(&self.max_refresh_waiters)
        {
            return Err(CredentialError::InvalidCacheOptions);
        }
        Ok(())
    }

    pub(super) fn timeouts(&self, existing: Option<&TimeoutConfig>) -> TimeoutConfig {
        let bound = |value: Option<Duration>, limit: Duration| match value {
            Some(value) => value.min(limit),
            None => limit,
        };
        TimeoutConfig::builder()
            .operation_timeout(bound(
                existing.and_then(TimeoutConfig::operation_timeout),
                self.resolve_timeout,
            ))
            .operation_attempt_timeout(bound(
                existing.and_then(TimeoutConfig::operation_attempt_timeout),
                self.resolve_timeout,
            ))
            .connect_timeout(bound(
                existing.and_then(TimeoutConfig::connect_timeout),
                self.resolve_timeout.min(Duration::from_secs(10)),
            ))
            .read_timeout(bound(
                existing.and_then(TimeoutConfig::read_timeout),
                self.resolve_timeout,
            ))
            .build()
    }
}

fn bounded(value: Duration, max_seconds: u64) -> bool {
    value >= Duration::from_millis(1) && value <= Duration::from_secs(max_seconds)
}

pub(super) fn validate_profile(profile: Option<&str>) -> Result<(), CredentialError> {
    if profile.is_some_and(|value| {
        value.is_empty() || value.len() > 256 || value.bytes().any(|byte| byte.is_ascii_control())
    }) {
        return Err(CredentialError::InvalidProfile);
    }
    Ok(())
}

pub(super) fn validate_region(region: &str) -> Result<(), CredentialError> {
    if region.is_empty()
        || region.len() > 63
        || !region
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || region.split('-').any(str::is_empty)
        || region.split('-').count() < 3
        || !region.as_bytes().last().is_some_and(u8::is_ascii_digit)
    {
        return Err(CredentialError::InvalidRegion);
    }
    Ok(())
}
