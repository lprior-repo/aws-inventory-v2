use std::{ops::RangeInclusive, path::PathBuf, time::Duration};

use super::TransportError;

#[derive(Clone, Debug)]
pub struct Config {
    pub request_deadline: Duration,

    pub connect_timeout: Duration,

    pub response_body_limit: usize,

    pub max_connections: usize,

    pub idle_timeout: Duration,

    pub pool_idle_per_host: usize,

    pub extra_ca_bundle: Option<PathBuf>,

    pub allow_plain_http: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            request_deadline: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
            response_body_limit: 8 * 1024 * 1024,
            max_connections: 4_096,
            // AWS service endpoints commonly close idle connections at 60s.
            idle_timeout: Duration::from_secs(55),
            pool_idle_per_host: 64,
            extra_ca_bundle: None,
            allow_plain_http: false,
        }
    }
}

impl Config {
    #[must_use]
    pub fn idle_timeout_range(&self) -> RangeInclusive<Duration> {
        Duration::from_millis(1)..=Duration::from_secs(90)
    }

    pub(super) fn validate(&self) -> Result<(), TransportError> {
        if !(Duration::from_millis(2)..=Duration::from_secs(300)).contains(&self.request_deadline)
            || self.connect_timeout.is_zero()
            || self.connect_timeout > self.request_deadline
        {
            return Err(TransportError::InvalidRequest(
                "request deadline or connector timeout is out of range",
            ));
        }
        if !self.idle_timeout_range().contains(&self.idle_timeout) {
            return Err(TransportError::InvalidRequest(
                "pool idle timeout is out of range",
            ));
        }
        if !(1..=64 * 1024 * 1024).contains(&self.response_body_limit)
            || !(1..=tokio::sync::Semaphore::MAX_PERMITS).contains(&self.max_connections)
            || !(1..=self.max_connections).contains(&self.pool_idle_per_host)
        {
            return Err(TransportError::InvalidRequest(
                "invalid body or connection limit",
            ));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::{Config, Duration};

    #[test]
    fn defaults_are_valid() {
        let config = Config::default();

        assert_eq!(config.request_deadline, Duration::from_secs(30));
        assert_eq!(config.connect_timeout, Duration::from_secs(10));
        assert_eq!(config.max_connections, 4_096);
        assert_eq!(config.pool_idle_per_host, 64);
        assert_eq!(config.idle_timeout, Duration::from_secs(55));
        assert!(config.validate().is_ok());
    }

    #[test]
    fn host_sized_connection_budgets_above_the_default_are_accepted() {
        let config = Config {
            max_connections: 28_231,
            ..Config::default()
        };

        assert!(config.validate().is_ok());
    }

    #[test]
    fn connection_budget_cannot_exceed_the_connector_semaphore() {
        let config = Config {
            max_connections: tokio::sync::Semaphore::MAX_PERMITS.saturating_add(1),
            ..Config::default()
        };

        assert!(config.validate().is_err());
    }
    #[test]
    fn per_host_idle_connections_cannot_exceed_the_global_budget() {
        let config = Config {
            max_connections: 64,
            pool_idle_per_host: 65,
            ..Config::default()
        };

        assert!(config.validate().is_err());
    }
}
