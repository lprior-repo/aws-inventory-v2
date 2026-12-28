use crate::inventory::StoreError;
use std::num::NonZeroUsize;
use std::time::Duration;

const DEFAULT_COPY_MIN_ROWS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PgWriteConfig {
    max_connections: u32,
    copy_min_rows: usize,
    acquire_timeout: Duration,
}

impl Default for PgWriteConfig {
    fn default() -> Self {
        Self {
            max_connections: 8,
            copy_min_rows: DEFAULT_COPY_MIN_ROWS,
            acquire_timeout: Duration::from_secs(5),
        }
    }
}

impl PgWriteConfig {
    pub fn new(max_connections: u32) -> Result<Self, StoreError> {
        if !(1..=64).contains(&max_connections) {
            return Err(StoreError::Invalid("PostgreSQL pool size must be 1..=64"));
        }
        Ok(Self {
            max_connections,
            ..Self::default()
        })
    }

    pub fn max_connections(self) -> u32 {
        self.max_connections
    }

    #[must_use]
    pub fn with_fleet_lease(self, lease_seconds: u16) -> Self {
        let cadence_ms = u64::from(lease_seconds) * 1_000 / 3;
        Self {
            acquire_timeout: Duration::from_millis(cadence_ms.min(30_000)),
            ..self
        }
    }

    pub(super) fn acquire_timeout(self) -> Duration {
        self.acquire_timeout
    }

    #[must_use]
    pub fn with_copy_min_rows(self, rows: NonZeroUsize) -> Self {
        Self {
            copy_min_rows: rows.get(),
            ..self
        }
    }

    pub(super) fn copy_min_rows(self) -> usize {
        self.copy_min_rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fleet_pool_wait_is_bounded_by_renewal_cadence_and_thirty_seconds() -> Result<(), StoreError>
    {
        let config = PgWriteConfig::new(12)?;
        assert_eq!(config.acquire_timeout(), Duration::from_secs(5));
        for (seconds, millis) in [(30, 10_000), (61, 20_333), (90, 30_000), (3_600, 30_000)] {
            let fleet = config.with_fleet_lease(seconds);
            assert_eq!(fleet.max_connections(), 12);
            assert_eq!(fleet.acquire_timeout(), Duration::from_millis(millis));
        }
        Ok(())
    }
}
