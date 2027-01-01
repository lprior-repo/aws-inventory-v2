use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OptionsSpec {
    pub queue_capacity: u16,
    pub retained_jobs: u32,
    pub max_attempts: u8,
    pub report_bytes: u32,
    pub connections: u16,
    pub clients: u16,
    pub request_timeout_ms: u32,
    pub database_timeout_ms: u32,
    pub lease_ms: u32,
    pub poll_ms: u32,
    pub queue_poll_ms: u32,
}

impl Default for OptionsSpec {
    fn default() -> Self {
        Self {
            queue_capacity: 64,
            retained_jobs: 512,
            max_attempts: 3,
            report_bytes: 67_108_864,
            connections: 4,
            clients: 32,
            request_timeout_ms: 10_000,
            database_timeout_ms: 5_000,
            lease_ms: 60_000,
            poll_ms: 100,
            queue_poll_ms: 1000,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Options(OptionsSpec);

impl Options {
    pub fn new(spec: OptionsSpec) -> Result<Self> {
        if !(1..=4096).contains(&spec.queue_capacity)
            || !(2..=65_536).contains(&spec.retained_jobs)
            || spec.retained_jobs <= u32::from(spec.queue_capacity)
            || !(1..=10).contains(&spec.max_attempts)
            || !(1024..=134_217_728).contains(&spec.report_bytes)
            || !(2..=16).contains(&spec.connections)
            || !(1..=256).contains(&spec.clients)
            || !(100..=60_000).contains(&spec.request_timeout_ms)
            || !(100..=10_000).contains(&spec.database_timeout_ms)
            || !(5_000..=300_000).contains(&spec.lease_ms)
            || !(10..=10_000).contains(&spec.poll_ms)
            || !(100..=60_000).contains(&spec.queue_poll_ms)
            || spec.database_timeout_ms.saturating_mul(3) >= spec.lease_ms
            || spec.poll_ms.saturating_mul(3) >= spec.lease_ms
        {
            return Err(Error::Invalid("control limits"));
        }
        Ok(Self(spec))
    }
    #[must_use]
    pub const fn spec(self) -> OptionsSpec {
        self.0
    }
    #[must_use]
    pub fn request_timeout(self) -> Duration {
        Duration::from_millis(u64::from(self.0.request_timeout_ms))
    }
    #[must_use]
    pub fn heartbeat_interval(self) -> Duration {
        Duration::from_millis(u64::from(self.0.lease_ms.div_euclid(3)))
    }
    #[must_use]
    pub fn poll_interval(self) -> Duration {
        Duration::from_millis(u64::from(self.0.poll_ms))
    }
    #[must_use]
    pub fn queue_poll_interval(self) -> Duration {
        Duration::from_millis(u64::from(self.0.queue_poll_ms))
    }
}

#[cfg(test)]
mod invariant_tests;
