use serde::{Deserialize, Serialize};

use crate::{Error, Result, Shard};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BudgetSpec {
    pub execution_workers: u16,
    /// Parallel collectors within one account; omission uses available execution workers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_execution_workers: Option<u16>,
    pub active_accounts: u16,
    pub calls_per_account: u16,
    pub global_calls: u16,
    pub credential_resolutions: u16,
    /// Per-shard credential request rate; omission keeps the concurrency gate without pacing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sts_milli_requests_per_second: Option<u32>,
    pub page_memory_bytes: u64,
    pub response_bytes: u64,
    pub response_working_factor: u16,
    pub account_timeout_seconds: u32,
    pub shutdown_grace_seconds: u16,
    pub max_pages: u32,
    pub max_page_size: Option<u32>,
    pub max_rps_milli: Option<u32>,
    /// Initial whole requests/s; without a rate option the bucket is feedback-only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_rps: Option<u32>,
    /// In-flight requests per quota bucket; omission uses the account call window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_bucket_concurrency: Option<u16>,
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
            calls_per_account: 512,
            global_calls: 512,
            credential_resolutions: 32,
            sts_milli_requests_per_second: None,
            page_memory_bytes: 17_179_869_184,
            response_bytes: 8_388_608,
            response_working_factor: 4,
            account_timeout_seconds: 3_600,
            shutdown_grace_seconds: 60,
            max_pages: 100_000,
            max_page_size: None,
            max_rps_milli: None,
            initial_rps: None,
            per_bucket_concurrency: None,
            lease_seconds: 120,
            max_connection_idle_seconds: 2,
            idle_connections_per_host: 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Budget {
    spec: BudgetSpec,
    page_reservation: u64,
    effective_calls: u16,
}

impl Budget {
    pub fn new(spec: BudgetSpec) -> Result<Self> {
        validate_counts(&spec)?;
        validate_durations(&spec)?;
        validate_requests(&spec)?;
        validate_admission(&spec)?;
        let page_reservation = spec
            .response_bytes
            .checked_mul(u64::from(spec.response_working_factor))
            .and_then(|value| value.checked_add(65_536))
            .ok_or(Error::Overflow("page reservation"))?;
        let allowed = spec
            .page_memory_bytes
            .checked_div(page_reservation)
            .ok_or(Error::Overflow("page budget"))?;
        if allowed == 0 {
            return Err(Error::Setting(
                "page memory cannot admit one bounded response",
            ));
        }
        let effective = allowed.min(u64::from(spec.global_calls));
        let effective_calls =
            u16::try_from(effective).map_err(|_| Error::Overflow("effective calls"))?;
        Ok(Self {
            spec,
            page_reservation,
            effective_calls,
        })
    }

    pub fn spec(&self) -> &BudgetSpec {
        &self.spec
    }
    pub fn page_reservation_bytes(&self) -> u64 {
        self.page_reservation
    }
    pub fn effective_global_calls(&self) -> u16 {
        self.effective_calls
    }

    /// Divide the process execution budget across the maximum active account
    /// window. Account coordinators do not consume these collection slots.
    pub fn effective_account_execution_workers(&self, selected_accounts: usize) -> usize {
        let active = selected_accounts
            .min(usize::from(self.spec.active_accounts))
            .max(1);
        let available = usize::from(self.spec.execution_workers)
            .checked_div(active)
            .map_or(1, |value| value.max(1));
        available
            .min(usize::from(self.effective_calls))
            .min(usize::from(self.spec.calls_per_account))
            .min(usize::from(
                self.spec.account_execution_workers.unwrap_or(u16::MAX),
            ))
    }

    pub fn per_shard_sts_milli_rps(&self, shard: Shard) -> Result<Option<u32>> {
        self.spec
            .sts_milli_requests_per_second
            .map(|rate| {
                rate.checked_div(u32::from(shard.count()))
                    .filter(|value| *value > 0)
                    .ok_or(Error::Setting("STS rate is too small for the shard layout"))
            })
            .transpose()
    }

    pub fn configured_call_window(&self) -> u64 {
        u64::from(self.spec.active_accounts).saturating_mul(u64::from(self.spec.calls_per_account))
    }
}

fn validate_counts(spec: &BudgetSpec) -> Result<()> {
    if !(1..=64).contains(&spec.execution_workers) {
        return Err(Error::Setting("execution_workers must be 1..=64"));
    }
    if !(1..=1_024).contains(&spec.active_accounts) {
        return Err(Error::Setting("active_accounts must be 1..=1024"));
    }
    if !(1..=4_096).contains(&spec.calls_per_account) || !(1..=4_096).contains(&spec.global_calls) {
        return Err(Error::Setting("call limits must be 1..=4096"));
    }
    if !(1..=256).contains(&spec.credential_resolutions) {
        return Err(Error::Setting("credential_resolutions must be 1..=256"));
    }
    if spec
        .sts_milli_requests_per_second
        .is_some_and(|rate| !(1..=1_000_000).contains(&rate))
    {
        return Err(Error::Setting("STS milli-rate must be 1..=1000000"));
    }
    if !(65_536..=68_719_476_736).contains(&spec.page_memory_bytes) {
        return Err(Error::Setting("page memory must be 64KiB..=64GiB"));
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
    if spec.account_execution_workers.is_some_and(|workers| {
        !(1..=spec.execution_workers.min(spec.calls_per_account)).contains(&workers)
    }) {
        return Err(Error::Setting(
            "account_execution_workers must be 1..=min(execution_workers, calls_per_account)",
        ));
    }
    if spec
        .per_bucket_concurrency
        .is_some_and(|value| !(1..=spec.calls_per_account).contains(&value))
    {
        return Err(Error::Setting(
            "per_bucket_concurrency must be 1..=calls_per_account",
        ));
    }
    if let Some(initial) = spec.initial_rps {
        if !(1..=100_000).contains(&initial) {
            return Err(Error::Setting("initial_rps must be 1..=100000"));
        }
        if spec
            .max_rps_milli
            .is_some_and(|cap| cap < 1_000 || initial > cap.saturating_div(1_000))
        {
            return Err(Error::Setting(
                "initial_rps cannot exceed the rate ceiling or use a fractional rate policy",
            ));
        }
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
    if spec.max_rps_milli.is_some_and(|value| {
        !(4..=100_000_000).contains(&value) || (value >= 1_000 && !value.is_multiple_of(1_000))
    }) {
        return Err(Error::Setting(
            "rate must be a positive whole RPS or a fractional rate below one RPS",
        ));
    }
    Ok(())
}
