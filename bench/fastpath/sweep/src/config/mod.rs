//! Validated run configuration built from the command line.

mod cli;

pub use cli::Cli;

use crate::endpoints::{self, Override};
use crate::{Error, Result};
use std::path::PathBuf;
use std::time::Duration;

/// Validated configuration. Holds the database URL, so it has no `Debug` impl.
pub struct Config {
    pub profile: Option<String>,
    pub home_region: String,
    /// Explicit regions (sorted, unique), or `None` for DescribeRegions discovery.
    pub regions: Option<Vec<String>>,
    /// Normalised module names to sweep, or `None` for all.
    pub services: Option<Vec<String>>,
    pub endpoint_override: Option<Override>,
    pub ca_file: Option<PathBuf>,
    pub max_connections: usize,
    pub deadline: Duration,
    pub request_timeout: Duration,
    pub json_report: Option<PathBuf>,
    /// `None` when `--no-db` is set.
    pub database_url: Option<String>,
    pub keep: u32,
    /// Byte budget for batches in flight to the writer.
    pub max_buffer_bytes: usize,
    pub pg_ca_file: Option<PathBuf>,
}

impl Config {
    pub fn from_cli(cli: Cli) -> Result<Self> {
        let usage = |m: &str| Error::Usage(m.to_owned());
        if !endpoints::valid_region(&cli.home_region) {
            return Err(usage("--home-region is not a valid region name"));
        }
        let regions = non_empty(cli.regions).map(|mut list| {
            list.sort();
            list.dedup();
            list
        });
        if let Some(bad) = regions
            .iter()
            .flatten()
            .find(|r| !endpoints::valid_region(r))
        {
            return Err(Error::Usage(format!(
                "--regions has an invalid region name: {bad:?}"
            )));
        }
        let services = match non_empty(cli.services) {
            None => None,
            Some(list) => Some(validate_services(&list)?),
        };
        let endpoint_override = cli
            .endpoint_override
            .as_deref()
            .map(Override::parse)
            .transpose()?;
        if !(1..=10_000).contains(&cli.max_connections) {
            return Err(usage("--max-connections must be between 1 and 10000"));
        }
        if !(1..=86_400).contains(&cli.deadline_secs) {
            return Err(usage("--deadline-secs must be between 1 and 86400"));
        }
        if !(1..=600).contains(&cli.request_timeout_secs) {
            return Err(usage("--request-timeout-secs must be between 1 and 600"));
        }
        if !(1..=1000).contains(&cli.keep) {
            return Err(usage("--keep must be between 1 and 1000"));
        }
        if !(1..=65_536).contains(&cli.max_buffer_mb) {
            return Err(usage("--max-buffer-mb must be between 1 and 65536"));
        }
        if !cli.no_db && cli.database_url.is_none() {
            return Err(usage(
                "set --database-url or FASTSWEEP_DATABASE_URL, or pass --no-db",
            ));
        }
        Ok(Self {
            profile: cli.profile,
            home_region: cli.home_region,
            regions,
            services,
            endpoint_override,
            ca_file: cli.ca_file,
            max_connections: cli.max_connections,
            deadline: Duration::from_secs(cli.deadline_secs),
            request_timeout: Duration::from_secs(cli.request_timeout_secs),
            json_report: cli.json_report,
            database_url: if cli.no_db { None } else { cli.database_url },
            keep: cli.keep,
            max_buffer_bytes: cli.max_buffer_mb * 1024 * 1024,
            pg_ca_file: cli.pg_ca_file,
        })
    }
}

/// Checks `--services` against the registry's module names. An unknown name is a
/// usage error that lists the valid ones.
fn validate_services(list: &[String]) -> Result<Vec<String>> {
    let known = crate::schedule::known_modules();
    let mut wanted = Vec::with_capacity(list.len());
    for name in list {
        let normal = normalise_module(name);
        if !known.iter().any(|(key, _)| *key == normal) {
            let names: Vec<&str> = known.iter().map(|(_, module)| module.as_str()).collect();
            return Err(Error::Usage(format!(
                "--services: unknown module {name:?}; valid modules: {}",
                names.join(", ")
            )));
        }
        wanted.push(normal);
    }
    Ok(wanted)
}

fn non_empty(list: Vec<String>) -> Option<Vec<String>> {
    let list: Vec<String> = list
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    (!list.is_empty()).then_some(list)
}

/// Module names compare without case, `-` or `_`: `route-53`, `route_53` and `route53` are equal.
pub fn normalise_module(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn parse(args: &[&str]) -> Result<Config> {
        let mut full = vec!["fastsweep"];
        full.extend_from_slice(args);
        Config::from_cli(Cli::try_parse_from(full).map_err(|e| Error::Usage(e.to_string()))?)
    }

    #[test]
    fn no_db_needs_no_url_but_a_database_run_does() {
        assert!(parse(&["--no-db"]).unwrap().database_url.is_none());
        assert!(matches!(parse(&[]), Err(Error::Usage(_))));
        let cfg = parse(&["--database-url", "postgres://x"]).unwrap();
        assert_eq!(cfg.database_url.as_deref(), Some("postgres://x"));
    }

    #[test]
    fn regions_are_sorted_and_deduplicated_and_checked() {
        let cfg = parse(&["--no-db", "--regions", "us-east-1,eu-west-1,us-east-1"]).unwrap();
        assert_eq!(cfg.regions.unwrap(), ["eu-west-1", "us-east-1"]);
        assert!(parse(&["--no-db", "--regions", "us-east-1,evil.com"]).is_err());
    }

    #[test]
    fn services_are_checked_against_the_registry() {
        let cfg = parse(&["--no-db", "--services", "route-53,ec2"]).unwrap();
        assert_eq!(cfg.services.unwrap(), ["route53", "ec2"]);
        let err = parse(&["--no-db", "--services", "ec2,nope"]).err().unwrap();
        let text = err.to_string();
        assert!(text.contains("nope") && text.contains("iam"), "{text}");
    }

    #[test]
    fn bounds_are_enforced() {
        assert!(parse(&["--no-db", "--max-connections", "0"]).is_err());
        assert!(parse(&["--no-db", "--deadline-secs", "0"]).is_err());
        assert!(parse(&["--no-db", "--keep", "0"]).is_err());
        assert!(parse(&["--no-db", "--max-buffer-mb", "0"]).is_err());
        assert!(parse(&["--no-db", "--endpoint-override", "127.0.0.1:1"]).is_err());
        let cfg = parse(&["--no-db", "--endpoint-override", "https://127.0.0.1:9443"]).unwrap();
        assert!(cfg.endpoint_override.unwrap().tls);
        assert_eq!(parse(&["--no-db"]).unwrap().max_buffer_bytes, 512 << 20);
    }

    #[test]
    fn debug_output_never_shows_the_database_url() {
        let cli = Cli::try_parse_from(["fastsweep", "--database-url", "postgres://u:hunter2@h/db"])
            .unwrap();
        let text = format!("{cli:?}");
        assert!(!text.contains("hunter2"), "{text}");
        assert!(text.contains("<redacted>"), "{text}");
    }

    #[test]
    fn module_names_normalise() {
        assert_eq!(normalise_module("Route_53"), "route53");
        assert_eq!(normalise_module("cloudwatch-logs"), "cloudwatchlogs");
    }
}
