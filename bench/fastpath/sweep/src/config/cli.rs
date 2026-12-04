//! Command line definition for `fastsweep`.

use clap::Parser;
use std::path::PathBuf;

/// Inventory one AWS account across every enabled region into PostgreSQL.
#[derive(Debug, Parser)]
#[command(name = "fastsweep", version, about)]
pub struct Cli {
    /// Shared-config profile. Wins over environment keys and AWS_PROFILE.
    #[arg(long)]
    pub profile: Option<String>,

    /// Region for DescribeRegions discovery and GetCallerIdentity.
    #[arg(long, default_value = "us-east-1")]
    pub home_region: String,

    /// Sweep these regions (comma separated) instead of discovering them.
    #[arg(long, value_delimiter = ',')]
    pub regions: Vec<String>,

    /// Sweep only these modules (comma separated, e.g. ec2,iam). Default: all.
    #[arg(long, value_delimiter = ',')]
    pub services: Vec<String>,

    /// Send every connection to this URL (http:// or https://) instead of AWS.
    /// The Host header, TLS server name and signature keep the real AWS host.
    #[arg(long, value_name = "URL")]
    pub endpoint_override: Option<String>,

    /// PEM file of CA certificates that replaces the system roots (for a self-signed mock).
    #[arg(long, value_name = "PEM")]
    pub ca_file: Option<PathBuf>,

    /// Most chains (and so connections) open at once.
    #[arg(long, default_value_t = 1024)]
    pub max_connections: usize,

    /// Sweep deadline in seconds. Unfinished chains are recorded as timeouts.
    #[arg(long, default_value_t = 300)]
    pub deadline_secs: u64,

    /// Connect and per-request timeout in seconds (connect is capped at 5 s).
    #[arg(long, default_value_t = 30)]
    pub request_timeout_secs: u64,

    /// Also write the report as JSON to this file.
    #[arg(long, value_name = "FILE")]
    pub json_report: Option<PathBuf>,

    /// Collect and decode only. Skips PostgreSQL entirely.
    #[arg(long)]
    pub no_db: bool,

    /// PostgreSQL URL. Passing it on the command line exposes it in the process list.
    #[arg(long, env = "FASTSWEEP_DATABASE_URL", hide_env_values = true)]
    pub database_url: Option<String>,

    /// Complete sweeps to keep in the database.
    #[arg(long, default_value_t = 2)]
    pub keep: u32,
}
