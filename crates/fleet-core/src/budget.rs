use serde::{Deserialize, Serialize};

use crate::host::{Host, HostMemory, resolve_account_workers};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BudgetSpec {
    pub execution_workers: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_execution_workers: Option<usize>,
    pub active_accounts: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_memory_bytes: Option<u64>,
    pub response_bytes: u64,
    pub response_working_factor: u16,
    pub account_timeout_seconds: u32,
    pub shutdown_grace_seconds: u16,
    pub max_pages: u32,
    pub max_page_size: Option<u32>,
    pub lease_seconds: u16,
    pub max_connection_idle_seconds: u16,
    pub idle_connections_per_host: u16,
}

impl Default for BudgetSpec {
    fn default() -> Self {
        Self {
            execution_workers: 8,
            account_execution_workers: None,
            active_accounts: 32,
            page_memory_bytes: None,
            response_bytes: 8_388_608,
            response_working_factor: 4,
            account_timeout_seconds: 3_600,
            shutdown_grace_seconds: 60,
            max_pages: 100_000,
            max_page_size: None,
            lease_seconds: 120,
            max_connection_idle_seconds: 90,
            idle_connections_per_host: 16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageMemory {
    Configured(u64),
    Host(HostMemory),
}

impl PageMemory {
    #[must_use]
    pub fn bytes(self) -> u64 {
        match self {
            Self::Configured(bytes) => bytes,
            Self::Host(memory) => memory.bytes,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Budget {
    spec: BudgetSpec,
    page_memory: PageMemory,
    page_reservation: u64,
    effective_page_slots: u64,
    account_execution_workers: usize,
}

impl Budget {
    pub fn new(spec: BudgetSpec, host: &Host) -> Result<Self> {
        validate_counts(&spec)?;
        validate_durations(&spec)?;
        validate_requests(&spec)?;
        validate_admission(&spec)?;
        let page_reservation = spec
            .response_bytes
            .checked_mul(u64::from(spec.response_working_factor))
            .and_then(|value| value.checked_add(65_536))
            .ok_or(Error::Overflow("page reservation"))?;
        let page_memory = match spec.page_memory_bytes {
            Some(bytes) => PageMemory::Configured(bytes),
            None => PageMemory::Host(host.memory),
        };
        let effective_page_slots = page_memory
            .bytes()
            .checked_div(page_reservation)
            .ok_or(Error::Overflow("page budget"))?;
        if effective_page_slots == 0 {
            return Err(Error::Setting(
                "page memory cannot admit one bounded response",
            ));
        }
        let account_execution_workers =
            resolve_account_workers(spec.account_execution_workers, host.parallelism);
        Ok(Self {
            spec,
            page_memory,
            page_reservation,
            effective_page_slots,
            account_execution_workers,
        })
    }

    #[must_use]
    pub fn spec(&self) -> &BudgetSpec {
        &self.spec
    }
    #[must_use]
    pub fn page_memory(&self) -> PageMemory {
        self.page_memory
    }
    #[must_use]
    pub fn page_reservation_bytes(&self) -> u64 {
        self.page_reservation
    }
    #[must_use]
    pub fn effective_page_slots(&self) -> u64 {
        self.effective_page_slots
    }

    #[must_use]
    pub fn effective_account_execution_workers(&self) -> usize {
        self.account_execution_workers
    }
}

fn validate_counts(spec: &BudgetSpec) -> Result<()> {
    if !(1..=64).contains(&spec.execution_workers) {
        return Err(Error::Setting("execution_workers must be 1..=64"));
    }
    if !(1..=1_024).contains(&spec.active_accounts) {
        return Err(Error::Setting("active_accounts must be 1..=1024"));
    }

    if spec.page_memory_bytes.is_some_and(|bytes| bytes < 65_536) {
        return Err(Error::Setting("page memory must be at least 64KiB"));
    }
    if !(1_024..=67_108_864).contains(&spec.response_bytes) {
        return Err(Error::Setting("response_bytes must be 1KiB..=64MiB"));
    }
    if !(2..=32).contains(&spec.response_working_factor) {
        return Err(Error::Setting("response_working_factor must be 2..=32"));
    }
    Ok(())
}

fn validate_admission(spec: &BudgetSpec) -> Result<()> {
    if spec
        .account_execution_workers
        .is_some_and(|workers| workers == 0)
    {
        return Err(Error::Setting("account_execution_workers must be positive"));
    }
    Ok(())
}
fn validate_durations(spec: &BudgetSpec) -> Result<()> {
    if !(1..=86_400).contains(&spec.account_timeout_seconds) {
        return Err(Error::Setting("account timeout must be 1..=86400 seconds"));
    }
    if !(1..=600).contains(&spec.shutdown_grace_seconds) {
        return Err(Error::Setting("shutdown grace must be 1..=600 seconds"));
    }
    if !(30..=3_600).contains(&spec.lease_seconds) {
        return Err(Error::Setting("lease must be 30..=3600 seconds"));
    }
    if !(1..=90).contains(&spec.max_connection_idle_seconds) {
        return Err(Error::Setting(
            "connection idle lifetime must be 1..=90 seconds",
        ));
    }
    if !(1..=64).contains(&spec.idle_connections_per_host) {
        return Err(Error::Setting("idle connections per host must be 1..=64"));
    }
    Ok(())
}

fn validate_requests(spec: &BudgetSpec) -> Result<()> {
    if !(1..=1_000_000).contains(&spec.max_pages) {
        return Err(Error::Setting("max_pages must be 1..=1000000"));
    }
    if spec
        .max_page_size
        .is_some_and(|value| !(1..=1_000_000).contains(&value))
    {
        return Err(Error::Setting("max_page_size must be 1..=1000000"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{MemorySource, Parallelism};
    use std::num::NonZeroUsize;

    fn host(bytes: u64, parallelism: Parallelism) -> Host {
        Host {
            memory: HostMemory {
                bytes,
                source: MemorySource::Cgroup,
            },
            parallelism,
        }
    }

    macro_rules! check_bounds {
        ($validate:ident, $field:ident, $below:expr, $min:expr, $max:expr, $above:expr) => {
            for (value, valid) in [($below, false), ($min, true), ($max, true), ($above, false)] {
                let spec = BudgetSpec {
                    $field: value,
                    ..BudgetSpec::default()
                };
                assert_eq!(
                    $validate(&spec).is_ok(),
                    valid,
                    "{} = {value:?}",
                    stringify!($field)
                );
            }
        };
    }

    #[test]
    fn count_limits_include_both_endpoints() {
        check_bounds!(validate_counts, execution_workers, 0, 1, 64, 65);
        check_bounds!(validate_counts, active_accounts, 0, 1, 1_024, 1_025);
        check_bounds!(
            validate_counts,
            response_bytes,
            1_023,
            1_024,
            67_108_864,
            67_108_865
        );
        check_bounds!(validate_counts, response_working_factor, 1, 2, 32, 33);
        for (bytes, valid) in [(65_535, false), (65_536, true)] {
            let spec = BudgetSpec {
                page_memory_bytes: Some(bytes),
                ..BudgetSpec::default()
            };
            assert_eq!(validate_counts(&spec).is_ok(), valid);
        }
    }

    #[test]
    fn duration_and_request_limits_include_both_endpoints() {
        check_bounds!(
            validate_durations,
            account_timeout_seconds,
            0,
            1,
            86_400,
            86_401
        );
        check_bounds!(validate_durations, shutdown_grace_seconds, 0, 1, 600, 601);
        check_bounds!(validate_durations, lease_seconds, 29, 30, 3_600, 3_601);
        check_bounds!(
            validate_durations,
            max_connection_idle_seconds,
            0,
            1,
            90,
            91
        );
        check_bounds!(validate_durations, idle_connections_per_host, 0, 1, 64, 65);
        check_bounds!(validate_requests, max_pages, 0, 1, 1_000_000, 1_000_001);
        check_bounds!(
            validate_requests,
            max_page_size,
            Some(0),
            Some(1),
            Some(1_000_000),
            Some(1_000_001)
        );
    }

    #[test]
    fn oversized_inputs_are_rejected_before_reservation_arithmetic() {
        let machine = host(u64::MAX, Parallelism::Unavailable);
        for (response_bytes, response_working_factor) in
            [(u64::MAX, 2), (u64::MAX / 2, 2), (1_024, u16::MAX)]
        {
            let spec = BudgetSpec {
                response_bytes,
                response_working_factor,
                ..BudgetSpec::default()
            };
            assert!(matches!(
                Budget::new(spec, &machine),
                Err(Error::Setting(_))
            ));
        }
    }

    #[test]
    fn admission_counts_only_complete_reservations() -> Result<()> {
        for (response_bytes, response_working_factor, reservation) in
            [(1_024, 2, 67_584_u64), (67_108_864, 32, 2_147_549_184)]
        {
            for (bytes, slots) in [
                (reservation.saturating_sub(1), 0),
                (reservation, 1),
                (reservation.saturating_mul(2).saturating_sub(1), 1),
                (reservation.saturating_mul(2), 2),
                (u64::MAX, u64::MAX.saturating_div(reservation)),
            ] {
                for configured in [false, true] {
                    let machine =
                        host(if configured { 0 } else { bytes }, Parallelism::Unavailable);
                    let spec = BudgetSpec {
                        response_bytes,
                        response_working_factor,
                        page_memory_bytes: configured.then_some(bytes),
                        ..BudgetSpec::default()
                    };
                    let result = Budget::new(spec, &machine);
                    if slots == 0 {
                        assert!(matches!(
                            result,
                            Err(Error::Setting(
                                "page memory cannot admit one bounded response"
                            ))
                        ));
                    } else {
                        let budget = result?;
                        assert_eq!(budget.page_reservation_bytes(), reservation);
                        assert_eq!(budget.effective_page_slots(), slots);
                        assert_eq!(
                            budget.page_memory(),
                            if configured {
                                PageMemory::Configured(bytes)
                            } else {
                                PageMemory::Host(machine.memory)
                            }
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn worker_admission_precedes_host_resolution() -> Result<()> {
        for parallelism in [
            Parallelism::Unavailable,
            Parallelism::Measured(NonZeroUsize::MAX),
        ] {
            let machine = host(u64::MAX, parallelism);
            let invalid = BudgetSpec {
                account_execution_workers: Some(0),
                ..BudgetSpec::default()
            };
            assert!(validate_admission(&invalid).is_err());
            assert!(matches!(
                Budget::new(invalid, &machine),
                Err(Error::Setting(_))
            ));
            for requested in [None, Some(1), Some(7)] {
                let spec = BudgetSpec {
                    account_execution_workers: requested,
                    ..BudgetSpec::default()
                };
                let budget = Budget::new(spec, &machine)?;
                assert_eq!(
                    budget.effective_account_execution_workers(),
                    resolve_account_workers(requested, parallelism)
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
