use std::net::{Ipv4Addr, Ipv6Addr};

use inventory_core::{DEFAULT_MAX_PAGES, inventory::RegionId};

use super::{SweepConfig, SweepError};

const MAX_PAGES: u32 = 1_000_000;
const MAX_PAGE_SIZE: u32 = 1_000_000;

impl Default for SweepConfig {
    fn default() -> Self {
        Self {
            region: None,
            max_pages: DEFAULT_MAX_PAGES,
            account_execution_workers: 1,
            resume: false,
            endpoint: None,
            ca_bundle: None,
            regional_emulators: None,
            idle_timeout: None,
            pool_idle_per_host: None,
            slice_timeout_secs: None,
            max_page_size: None,
            catalog_loaded_ms: 0,
            phase_origin: None,
        }
    }
}

impl SweepConfig {
    pub(super) fn validate(&self) -> Result<(), SweepError> {
        if !(1..=MAX_PAGES).contains(&self.max_pages) {
            return Err(SweepError::InvalidConfig(
                "max-pages must be in 1..=1000000",
            ));
        }
        if self.account_execution_workers == 0 {
            return Err(SweepError::InvalidConfig(
                "account-execution-workers must be at least 1",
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
        self.requested_region().map(|_| ())?;
        override_uri(self.endpoint.as_deref(), self.ca_bundle.as_deref())?;
        if self.regional_emulators.is_some() && self.endpoint.is_some() {
            return Err(SweepError::InvalidConfig(
                "regional emulator routes cannot be combined with a single endpoint override",
            ));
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

    pub fn regional_endpoint(&self, signing_region: &str) -> Result<Option<&str>, SweepError> {
        self.regional_emulators
            .as_ref()
            .map(|routes| routes.for_signing_region(signing_region))
            .transpose()
            .map(|route| route.map(|item_route| item_route.endpoint()))
            .map_err(SweepError::InvalidConfig)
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
    let inner_host = match host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        Some(stripped) => stripped,
        None => host,
    };
    inner_host.eq_ignore_ascii_case("localhost")
        || inner_host
            .len()
            .checked_sub(".localhost".len())
            .and_then(|start| inner_host.get(start..))
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".localhost"))
        || inner_host
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback())
        || inner_host
            .parse::<Ipv6Addr>()
            .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_sweep_configuration_passes_validation() -> Result<(), SweepError> {
        SweepConfig {
            region: None,
            max_pages: 10,
            account_execution_workers: 1,
            resume: false,
            endpoint: None,
            ca_bundle: None,
            regional_emulators: None,
            idle_timeout: None,
            pool_idle_per_host: None,
            slice_timeout_secs: None,
            max_page_size: None,
            catalog_loaded_ms: 0,
            phase_origin: None,
        }
        .validate()
    }
    #[test]
    fn default_sweep_configuration_uses_full_cli_page_limit() -> Result<(), SweepError> {
        let config = SweepConfig::default();
        assert_eq!(config.max_pages, DEFAULT_MAX_PAGES);
        config.validate()
    }

    #[test]
    fn zero_account_workers_are_rejected() {
        let config = SweepConfig {
            account_execution_workers: 0,
            ..SweepConfig {
                region: None,
                max_pages: 1,
                account_execution_workers: 1,
                resume: false,
                endpoint: None,
                ca_bundle: None,
                regional_emulators: None,
                idle_timeout: None,
                pool_idle_per_host: None,
                slice_timeout_secs: None,
                max_page_size: None,
                catalog_loaded_ms: 0,
                phase_origin: None,
            }
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn bracketed_ipv6_loopback_is_allowed() {
        assert!(loopback("[::1]"));
        assert!(!loopback("[2001:db8::1]"));
    }
}
