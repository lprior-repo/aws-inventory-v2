use serde::{Deserialize, Serialize};

use crate::host::{resolve_account_workers, Host, HostMemory};
use crate::{Error, Result, Shard};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BudgetSpec {
    pub execution_workers: u16,
    /// Parallel collectors within one account; omission uses available CPUs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_execution_workers: Option<usize>,
    pub active_accounts: u16,
    pub credential_resolutions: u16,
    pub sts_milli_requests_per_second: u32,
    /// Page-reservation memory; omission uses the probed host memory.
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
            credential_resolutions: 32,
            sts_milli_requests_per_second: 400_000,
            page_memory_bytes: None,
            response_bytes: 8_388_608,
            response_working_factor: 4,
            account_timeout_seconds: 3_600,
            shutdown_grace_seconds: 60,
            max_pages: 100_000,
            max_page_size: None,
            lease_seconds: 120,
            max_connection_idle_seconds: 2,
            idle_connections_per_host: 2,
        }
    }
}

/// Memory the page reservations draw from, and where its size came from.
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
    /// Validates `spec` and resolves its host-derived defaults against `host`.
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

    pub fn spec(&self) -> &BudgetSpec {
        &self.spec
    }
    pub fn page_memory(&self) -> PageMemory {
        self.page_memory
    }
    pub fn page_reservation_bytes(&self) -> u64 {
        self.page_reservation
    }
    pub fn effective_page_slots(&self) -> u64 {
        self.effective_page_slots
    }

    pub fn effective_account_execution_workers(&self) -> usize {
        self.account_execution_workers
    }

    pub fn per_shard_sts_milli_rps(&self, shard: Shard) -> Result<u32> {
        let rate = self
            .spec
            .sts_milli_requests_per_second
            .checked_div(u32::from(shard.count()))
            .ok_or(Error::Overflow("sharded STS rate"))?;
        if rate == 0 {
            return Err(Error::Setting("STS rate is too small for the shard layout"));
        }
        Ok(rate)
    }
}

fn validate_counts(spec: &BudgetSpec) -> Result<()> {
    if !(1..=64).contains(&spec.execution_workers) {
        return Err(Error::Setting("execution_workers must be 1..=64"));
    }
    if !(1..=1_024).contains(&spec.active_accounts) {
        return Err(Error::Setting("active_accounts must be 1..=1024"));
    }

    if !(1..=256).contains(&spec.credential_resolutions) {
        return Err(Error::Setting("credential_resolutions must be 1..=256"));
    }
    if !(1..=1_000_000).contains(&spec.sts_milli_requests_per_second) {
        return Err(Error::Setting("STS milli-rate must be 1..=1000000"));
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
