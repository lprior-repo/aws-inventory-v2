use std::net::{Ipv4Addr, Ipv6Addr};

use inventory_core::inventory::RegionId;

use super::{SweepConfig, SweepError};

const MAX_PAGES: u32 = 1_000_000;
const MAX_PAGE_SIZE: u32 = 1_000_000;
const MAX_CONCURRENCY: usize = inventory_engine::limiter::MAX_CONCURRENCY;
const MAX_RPS: u32 = inventory_engine::limiter::MAX_REQUESTS_PER_SECOND;
const MIN_RPS_MILLI: u32 = 4;

impl SweepConfig {
    pub(super) fn validate(&self) -> Result<(), SweepError> {
        if !(1..=MAX_PAGES).contains(&self.max_pages) {
            return Err(SweepError::InvalidConfig(
                "max-pages must be in 1..=1000000",
            ));
        }
        if !(1..=MAX_CONCURRENCY).contains(&self.concurrency) {
            return Err(SweepError::InvalidConfig("concurrency must be in 1..=4096"));
        }
        if self
            .max_rps
            .is_some_and(|cap| !(1..=MAX_RPS).contains(&cap))
        {
            return Err(SweepError::InvalidConfig("max-rps must be in 1..=100000"));
        }
        if self
            .max_rps_milli
            .is_some_and(|cap| !(MIN_RPS_MILLI..=999).contains(&cap))
            || (self.max_rps.is_some() && self.max_rps_milli.is_some())
        {
            return Err(SweepError::InvalidConfig(
                "fractional max-rps must be in 0.004..=0.999",
            ));
        }
        if self
            .max_page_size
            .is_some_and(|size| !(1..=MAX_PAGE_SIZE).contains(&size))
        {
            return Err(SweepError::InvalidConfig(
                "max-page-size must be in 1..=1000000",
            ));
        }
        self.validate_admission()?;
        self.requested_region().map(|_| ())?;
        override_uri(self.endpoint.as_deref(), self.ca_bundle.as_deref())?;
        Ok(())
    }

    fn validate_admission(&self) -> Result<(), SweepError> {
        if !(1..=self.concurrency.min(64)).contains(&self.account_execution_workers) {
            return Err(SweepError::InvalidConfig(
                "account-execution-workers must be in 1..=min(concurrency, 64)",
            ));
        }
        if self
            .per_bucket_concurrency
            .is_some_and(|value| !(1..=self.concurrency).contains(&value))
        {
            return Err(SweepError::InvalidConfig(
                "per-bucket-concurrency must be in 1..=concurrency",
            ));
        }
        if let Some(initial) = self.initial_rps {
            if !(1..=MAX_RPS).contains(&initial) {
                return Err(SweepError::InvalidConfig(
                    "initial-rps must be in 1..=100000",
                ));
            }
            if self.max_rps_milli.is_some() || self.max_rps.is_some_and(|cap| initial > cap) {
                return Err(SweepError::InvalidConfig(
                    "initial-rps cannot exceed max-rps or use a fractional rate policy",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn requested_region(&self) -> Result<Option<RegionId>, SweepError> {
        self.region
            .as_deref()
            .map(|value| {
                RegionId::parse(value).map_err(|_| SweepError::InvalidConfig("region is invalid"))
            })
            .transpose()
    }

    pub(super) fn endpoint_override(&self) -> Result<Option<&str>, SweepError> {
        override_uri(self.endpoint.as_deref(), self.ca_bundle.as_deref())
    }
}

fn override_uri<'a>(
    endpoint: Option<&'a str>,
    ca_bundle: Option<&std::path::Path>,
) -> Result<Option<&'a str>, SweepError> {
    match (endpoint, ca_bundle) {
        (None, None) => Ok(None),
        (Some(value), Some(path)) => {
            validate_override(value, path)?;
            Ok(Some(value))
        }
        _ => Err(SweepError::InvalidConfig(
            "endpoint overrides require both --endpoint and --ca-bundle",
        )),
    }
}

fn validate_override(value: &str, ca_bundle: &std::path::Path) -> Result<(), SweepError> {
    let uri = value
        .parse::<http::Uri>()
        .map_err(|_| SweepError::InvalidConfig("endpoint is not a valid URI"))?;
    let authority = uri
        .authority()
        .ok_or(SweepError::InvalidConfig("endpoint authority is required"))?;
    if uri.scheme_str() != Some("https")
        || authority.as_str().contains('@')
        || !loopback(authority.host())
    {
        return Err(SweepError::InvalidConfig(
            "endpoint override must be HTTPS on a loopback host",
        ));
    }
    validate_override_bundle(&uri, ca_bundle)?;
    Ok(())
}

fn validate_override_bundle(
    uri: &http::Uri,
    ca_bundle: &std::path::Path,
) -> Result<(), SweepError> {
    if uri
        .path_and_query()
        .is_some_and(|path| path.as_str().contains('?'))
        || !ca_bundle.is_file()
    {
        return Err(SweepError::InvalidConfig(
            "endpoint override requires a CA bundle file and no query",
        ));
    }
    Ok(())
}

fn loopback(host: &str) -> bool {
    let host = host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host);
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback())
        || host
            .parse::<Ipv6Addr>()
            .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_account_512_call_profile_passes_engine_validation() -> Result<(), SweepError> {
        SweepConfig {
            region: None,
            max_pages: 10,
            concurrency: 512,
            account_execution_workers: 1,
            resume: false,
            endpoint: None,
            ca_bundle: None,
            idle_timeout: None,
            pool_idle_per_host: None,
            slice_timeout_secs: None,
            max_rps: None,
            max_rps_milli: None,
            initial_rps: None,
            per_bucket_concurrency: None,
            max_page_size: None,
        }
        .validate()
    }

    #[test]
    fn bracketed_ipv6_loopback_is_allowed() {
        assert!(loopback("[::1]"));
        assert!(!loopback("[2001:db8::1]"));
    }
}
