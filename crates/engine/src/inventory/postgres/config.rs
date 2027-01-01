use crate::inventory::StoreError;
use std::num::NonZeroUsize;
use std::time::Duration;

/// Changed rows per page at which writes switch from UNNEST binds to COPY staging.
/// Smaller pages skip the per-commit temporary-table setup COPY staging needs.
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
    /// Configure a pool of 1..=64 connections.
    ///
    /// Graph projection requires at least two connections: delivery ownership
    /// retains one while projection work uses the other.
    pub fn new(max_connections: u32) -> Result<Self, StoreError> {
        if !(1..=64).contains(&max_connections) {
            return Err(StoreError::Invalid("PostgreSQL pool size must be 1..=64"));
        }
        Ok(Self {
            max_connections,
            ..Self::default()
        })
    }

    pub(super) fn validate_projection(self) -> Result<(), StoreError> {
        if self.max_connections < 2 {
            return Err(StoreError::Invalid(
                "PostgreSQL projection requires at least two pool connections",
            ));
        }
        Ok(())
    }

    #[must_use]
    pub fn max_connections(self) -> u32 {
        self.max_connections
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
    fn writer_and_projection_capacity_are_distinct() {
        for size in [0, 1, 2, 8, 64, 65, u32::MAX] {
            let config = PgWriteConfig::new(size);
            assert_eq!(config.is_ok(), (1..=64).contains(&size));
            assert_eq!(
                config.and_then(PgWriteConfig::validate_projection).is_ok(),
                (2..=64).contains(&size)
            );
        }
    }
}
