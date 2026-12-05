//! Validated run configuration built from the command line.

mod cli;

pub use cli::Cli;

use crate::endpoints::{self, Override};
use crate::{Error, Result};
use std::path::PathBuf;
use std::time::Duration;

/// File descriptors kept back from `--max-connections` for the database, the
/// credential files and standard streams.
pub const FD_RESERVE: u64 = 64;

/// Validated configuration. Holds the database URL, so it has no `Debug` impl.
pub struct Config {
    pub profile: Option<String>,
    pub home_region: String,
    /// Explicit regions (sorted, unique), or `None` for DescribeRegions discovery.
    pub regions: Option<Vec<String>>,
    /// Normalised module names to sweep, or `None` for all.
    pub services: Option<Vec<String>>,
    /// Whether the opt-in `list_resources` operation joins the default set.
    pub include_list_resources: bool,
    pub endpoint_override: Option<Override>,
    pub ca_file: Option<PathBuf>,
    pub max_connections: usize,
    pub reuse_connections: bool,
    pub deadline: Duration,
    pub request_timeout: Duration,
    pub chain_budget: Duration,
    pub json_report: Option<PathBuf>,
    /// `None` when `--no-db` is set.
    pub database_url: Option<String>,
    pub writers: usize,
    pub keep: u32,
    /// Pages at or above which a scope is sharded (see `--shard-pages`). 0 is off.
    pub shard_pages: u32,
    /// Chains per sharded scope (see `--shards`).
    pub shards: usize,
    /// Requests per name-split scope (see `--name-shards`).
    pub name_shards: usize,
    /// Every this many sweeps of an account runs its name scopes unsharded. 0 is off.
    pub shard_reconcile_every: u32,
    pub adaptive_name_shards: bool,
    pub forget_scopes_older_than_days: Option<u32>,
    /// Byte budget for batches in flight to the writers.
    pub max_buffer_bytes: usize,
    pub pg_ca_file: Option<PathBuf>,
    /// Non-fatal notices (for example, a clamped `--max-connections`), printed by `main`.
    pub warnings: Vec<String>,
}

impl Config {
    /// Validates the command line. `fd_soft` is the open-file limit after the
    /// process raised it, or `None` when it is unknown (then nothing is clamped).
    pub fn from_cli(cli: Cli, fd_soft: Option<u64>) -> Result<Self> {
        let usage = |m: &str| Error::Usage(m.to_owned());
        if !endpoints::valid_region(&cli.home_region) {
            return Err(usage("--home-region is not a valid region name"));
        }
        endpoints::check_partition(&cli.home_region)?;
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
        if let Some(list) = &regions {
            for region in list {
                endpoints::check_partition(region)?;
            }
        }
        let services = match non_empty(cli.services) {
            None => None,
            Some(list) => Some(validate_services(&list)?),
        };
        let include_list_resources = validate_include(&non_empty(cli.include).unwrap_or_default())?;
        let endpoint_override = cli
            .endpoint_override
            .as_deref()
            .map(Override::parse)
            .transpose()?;
        let mut warnings = Vec::new();
        let max_connections = clamp_connections(cli.max_connections, fd_soft, &mut warnings)?;
        if !(1..=86_400).contains(&cli.deadline_secs) {
            return Err(usage("--deadline-secs must be between 1 and 86400"));
        }
        if !(1..=600).contains(&cli.request_timeout_secs) {
            return Err(usage("--request-timeout-secs must be between 1 and 600"));
        }
        let chain_budget_secs = match cli.chain_budget_secs {
            Some(secs) => {
                if !(1..=3_600).contains(&secs) {
                    return Err(usage("--chain-budget-secs must be between 1 and 3600"));
                }
                if secs >= cli.deadline_secs {
                    return Err(usage(&format!(
                        "--chain-budget-secs ({secs}) must be less than --deadline-secs ({}), \
                         so chains end before the sweep does",
                        cli.deadline_secs
                    )));
                }
                secs
            }
            // Not given: 240 s, clamped to the deadline minus 10 s (at least 10 s).
            None => 240_u64.min(cli.deadline_secs.saturating_sub(10).max(10)),
        };
        if !(1..=64).contains(&cli.writers) {
            return Err(usage("--writers must be between 1 and 64"));
        }
        if !(1..=1000).contains(&cli.keep) {
            return Err(usage("--keep must be between 1 and 1000"));
        }
        if !(crate::shard::MIN_SHARDS..=crate::shard::MAX_SHARDS).contains(&cli.shards) {
            return Err(usage("--shards must be between 2 and 16"));
        }
        if !(2..=1024).contains(&cli.name_shards) {
            return Err(usage("--name-shards must be between 2 and 1024"));
        }
        if let Some(days) = cli.forget_scopes_older_than_days
            && !(1..=36_500).contains(&days)
        {
            return Err(usage(
                "--forget-scopes-older-than-days must be between 1 and 36500",
            ));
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
            include_list_resources,
            endpoint_override,
            ca_file: cli.ca_file,
            max_connections,
            reuse_connections: cli.reuse_connections,
            deadline: Duration::from_secs(cli.deadline_secs),
            request_timeout: Duration::from_secs(cli.request_timeout_secs),
            chain_budget: Duration::from_secs(chain_budget_secs),
            json_report: cli.json_report,
            database_url: if cli.no_db { None } else { cli.database_url },
            writers: cli.writers,
            keep: cli.keep,
            shard_pages: cli.shard_pages,
            shards: cli.shards,
            name_shards: cli.name_shards,
            shard_reconcile_every: cli.shard_reconcile_every,
            adaptive_name_shards: cli.adaptive_name_shards,
            forget_scopes_older_than_days: cli.forget_scopes_older_than_days,
            max_buffer_bytes: cli.max_buffer_mb * 1024 * 1024,
            pg_ca_file: cli.pg_ca_file,
            warnings,
        })
    }
}

/// `--max-connections` must leave [`FD_RESERVE`] descriptors free. A larger value
/// is clamped with a warning; when the limit is unknown the value is kept.
fn clamp_connections(
    requested: usize,
    fd_soft: Option<u64>,
    warnings: &mut Vec<String>,
) -> Result<usize> {
    if !(1..=10_000).contains(&requested) {
        return Err(Error::Usage(
            "--max-connections must be between 1 and 10000".into(),
        ));
    }
    let Some(soft) = fd_soft else {
        return Ok(requested);
    };
    let room = usize::try_from(soft.saturating_sub(FD_RESERVE)).unwrap_or(usize::MAX);
    if requested <= room {
        return Ok(requested);
    }
    let clamped = room.max(1);
    warnings.push(format!(
        "--max-connections {requested} exceeds the open-file limit {soft} minus {FD_RESERVE}; using {clamped}"
    ));
    Ok(clamped)
}

/// Opt-in operations that `--include` accepts. Returns whether `list_resources` was named.
fn validate_include(list: &[String]) -> Result<bool> {
    let mut include = false;
    for name in list {
        match normalise_module(name).as_str() {
            "listresources" => include = true,
            _ => {
                return Err(Error::Usage(format!(
                    "--include: unknown operation {name:?}; the only opt-in operation is list_resources"
                )));
            }
        }
    }
    Ok(include)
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
        parse_with_fds(args, None)
    }

    fn parse_with_fds(args: &[&str], fd_soft: Option<u64>) -> Result<Config> {
        let mut full = vec!["fastsweep"];
        full.extend_from_slice(args);
        Config::from_cli(
            Cli::try_parse_from(full).map_err(|e| Error::Usage(e.to_string()))?,
            fd_soft,
        )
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
    fn non_aws_partitions_are_rejected_with_a_clear_error() {
        for region in [
            "cn-north-1",
            "us-gov-west-1",
            "us-iso-east-1",
            "us-isob-east-1",
            "eusc-de-east-1",
        ] {
            let err = parse(&["--no-db", "--home-region", region]).err().unwrap();
            assert!(err.to_string().contains("aws partition"), "{region}: {err}");
            let err = parse(&["--no-db", "--regions", region]).err().unwrap();
            assert!(err.to_string().contains(region), "{region}: {err}");
        }
        assert!(parse(&["--no-db", "--home-region", "ap-southeast-7"]).is_ok());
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
    fn list_resources_is_opt_in_only() {
        assert!(!parse(&["--no-db"]).unwrap().include_list_resources);
        let cfg = parse(&["--no-db", "--include", "list_resources"]).unwrap();
        assert!(cfg.include_list_resources);
        let err = parse(&["--no-db", "--include", "ec2"]).err().unwrap();
        assert!(err.to_string().contains("list_resources"), "{err}");
    }

    #[test]
    fn cross_chain_connection_reuse_is_opt_in() {
        assert!(!parse(&["--no-db"]).unwrap().reuse_connections);
        assert!(
            parse(&["--no-db", "--reuse-connections"])
                .unwrap()
                .reuse_connections
        );
    }

    #[test]
    fn bounds_are_enforced() {
        assert!(parse(&["--no-db", "--max-connections", "0"]).is_err());
        assert!(parse(&["--no-db", "--deadline-secs", "0"]).is_err());
        assert!(parse(&["--no-db", "--keep", "0"]).is_err());
        assert!(parse(&["--no-db", "--writers", "0"]).is_err());
        assert!(parse(&["--no-db", "--writers", "65"]).is_err());
        assert!(parse(&["--no-db", "--chain-budget-secs", "0"]).is_err());
        assert!(parse(&["--no-db", "--forget-scopes-older-than-days", "0"]).is_err());
        assert!(parse(&["--no-db", "--max-buffer-mb", "0"]).is_err());
        assert!(parse(&["--no-db", "--endpoint-override", "127.0.0.1:1"]).is_err());
        let cfg = parse(&["--no-db", "--endpoint-override", "https://127.0.0.1:9443"]).unwrap();
        assert!(cfg.endpoint_override.unwrap().tls);
        let cfg = parse(&["--no-db"]).unwrap();
        assert_eq!(cfg.max_buffer_bytes, 512 << 20);
        assert_eq!(cfg.request_timeout, Duration::from_secs(15));
        assert_eq!(cfg.chain_budget, Duration::from_secs(240));
        assert_eq!(cfg.writers, 4);
        assert!(cfg.forget_scopes_older_than_days.is_none());
    }

    #[test]
    fn max_connections_is_clamped_to_the_open_file_limit() {
        let cfg = parse_with_fds(&["--no-db", "--max-connections", "1000"], Some(256)).unwrap();
        assert_eq!(cfg.max_connections, 256 - FD_RESERVE as usize);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        let cfg = parse_with_fds(&["--no-db", "--max-connections", "100"], Some(256)).unwrap();
        assert_eq!(cfg.max_connections, 100);
        assert!(cfg.warnings.is_empty());
        let cfg = parse_with_fds(&["--no-db", "--max-connections", "1000"], None).unwrap();
        assert_eq!(cfg.max_connections, 1000);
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

    #[test]
    fn the_chain_budget_is_clamped_below_a_short_deadline_unless_given() {
        let cfg = parse(&["--no-db", "--deadline-secs", "30"]).unwrap();
        assert_eq!(cfg.chain_budget, Duration::from_secs(20));
        let cfg = parse(&["--no-db", "--deadline-secs", "15"]).unwrap();
        assert_eq!(cfg.chain_budget, Duration::from_secs(10));
        let err = parse(&[
            "--no-db",
            "--deadline-secs",
            "30",
            "--chain-budget-secs",
            "45",
        ])
        .err()
        .expect("an explicit conflict must fail")
        .to_string();
        assert!(err.contains("(45)") && err.contains("(30)"), "{err}");
    }
}
