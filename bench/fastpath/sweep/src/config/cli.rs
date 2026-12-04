//! Command line definition for `fastsweep`.

use clap::Parser;
use std::path::PathBuf;

/// Inventory one AWS account across every enabled region into PostgreSQL.
#[derive(Parser)]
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

    /// Per-request timeout in seconds. TCP and TLS connects have their own fixed 5 s cap.
    #[arg(long, default_value_t = 30)]
    pub request_timeout_secs: u64,

    /// Also write the report as JSON to this file.
    #[arg(long, value_name = "FILE")]
    pub json_report: Option<PathBuf>,

    /// Collect and decode only. Skips PostgreSQL entirely.
    #[arg(long)]
    pub no_db: bool,

    /// PostgreSQL URL. Passing it on the command line exposes it in the process list.
    /// It must name `sslmode`: disable, require (encrypts, does not verify the
    /// certificate) or verify-full. Without `sslmode`, a Unix socket or loopback
    /// host means disable, and any other host is an error.
    #[arg(long, env = "FASTSWEEP_DATABASE_URL", hide_env_values = true)]
    pub database_url: Option<String>,

    /// Complete sweeps to keep per scope (table and region) in the database.
    #[arg(long, default_value_t = 2)]
    pub keep: u32,

    /// Memory budget for row batches in flight, in MiB. Chains reserve it in 256 KiB
    /// steps before a page is decoded. Connection read buffers (256 KiB per open
    /// connection, up to --max-connections) are separate and not counted here.
    #[arg(long, default_value_t = 512)]
    pub max_buffer_mb: usize,

    /// PEM CA file for sslmode=verify-full. Default: the system roots.
    #[arg(long, value_name = "PEM")]
    pub pg_ca_file: Option<PathBuf>,
}

impl std::fmt::Debug for Cli {
    /// Written by hand so the database URL (it can carry a password) never appears.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cli")
            .field("profile", &self.profile)
            .field("home_region", &self.home_region)
            .field("regions", &self.regions)
            .field("services", &self.services)
            .field("endpoint_override", &self.endpoint_override)
            .field("ca_file", &self.ca_file)
            .field("max_connections", &self.max_connections)
            .field("deadline_secs", &self.deadline_secs)
            .field("request_timeout_secs", &self.request_timeout_secs)
            .field("json_report", &self.json_report)
            .field("no_db", &self.no_db)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "<redacted>"),
            )
            .field("keep", &self.keep)
            .field("max_buffer_mb", &self.max_buffer_mb)
            .field("pg_ca_file", &self.pg_ca_file)
            .finish()
    }
}
