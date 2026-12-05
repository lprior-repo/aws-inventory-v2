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

    /// Region for DescribeRegions discovery and GetCallerIdentity. Its chains start at once.
    #[arg(long, default_value = "us-east-1")]
    pub home_region: String,

    /// Sweep these regions (comma separated) instead of discovering them.
    #[arg(long, value_delimiter = ',')]
    pub regions: Vec<String>,

    /// Sweep only these modules (comma separated, e.g. ec2,iam). Default: all
    /// modules except opt-in operations. Naming `resource_explorer_2` also selects its
    /// opt-in ListResources operation.
    #[arg(long, value_delimiter = ',')]
    pub services: Vec<String>,

    /// Opt-in operations to add to the default set (comma separated). Only
    /// `list_resources` exists: resource-explorer-2 ListResources returns every
    /// resource in every indexed view and is slow and costly on large accounts.
    #[arg(long, value_delimiter = ',')]
    pub include: Vec<String>,

    /// Send every connection to this URL (http:// or https://) instead of AWS.
    /// The Host header, TLS server name and signature keep the real AWS host.
    #[arg(long, value_name = "URL")]
    pub endpoint_override: Option<String>,

    /// PEM file of CA certificates that replaces the system roots (for a self-signed mock).
    #[arg(long, value_name = "PEM")]
    pub ca_file: Option<PathBuf>,

    /// Most chains (and so connections) open at once. Clamped to the open-file limit minus 64.
    #[arg(long, default_value_t = 1024)]
    pub max_connections: usize,

    /// Reuse idle keep-alive connections between chains. Experimental and off by default.
    #[arg(long)]
    pub reuse_connections: bool,

    /// Sweep deadline in seconds. Unfinished chains are recorded as timeouts.
    #[arg(long, default_value_t = 300)]
    pub deadline_secs: u64,

    /// Per-request timeout in seconds. TCP and TLS connects have their own fixed 5 s cap.
    #[arg(long, default_value_t = 15)]
    pub request_timeout_secs: u64,

    /// Wall-clock budget of one chain (one operation in one region), including retries.
    /// Time spent waiting for the writer or for memory budget does not count. A chain past
    /// its budget is recorded as `timeout` with code ChainBudget. Unset, it is 240 s, or
    /// the deadline minus 10 s when that is shorter (never below 10 s). Set explicitly, it
    /// must be below the deadline.
    #[arg(long, value_name = "SECS")]
    pub chain_budget_secs: Option<u64>,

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

    /// Connections that load batches into PostgreSQL, each in its own short COPY transaction.
    #[arg(long, default_value_t = 4)]
    pub writers: usize,

    /// Complete sweeps to keep per scope (account, table and region) in the database.
    #[arg(long, default_value_t = 2)]
    pub keep: u32,

    /// A scope that needed at least this many pages in the previous sweep of the account is
    /// listed by --shards chains, each over a slice of the resource IDs. 0 turns sharding off.
    #[arg(long, value_name = "PAGES", default_value_t = crate::shard::DEFAULT_SHARD_PAGES)]
    pub shard_pages: u32,

    /// Chains per sharded scope, from 2 to 16.
    #[arg(long, value_name = "K", default_value_t = crate::shard::DEFAULT_SHARDS)]
    pub shards: usize,

    /// Experimental maximum root lanes per name-split scope (CloudWatch Logs, SSM), from 2 to
    /// 1024. The safe default keeps one root lane; explicitly set this to enable adaptive fan-out.
    #[arg(long, value_name = "N", default_value_t = crate::shard::DEFAULT_NAME_SHARDS)]
    pub name_shards: usize,

    /// Enable experimental adaptive expansion of heavy name prefixes. Without this flag,
    /// Logs and SSM use only their complete modeled root lanes.
    #[arg(long)]
    pub adaptive_name_shards: bool,

    /// Every Nth successful observation of each selected name-split scope runs that scope
    /// unsharded. Unselected scopes do not advance their cadence. 0 turns reconciliation off.
    #[arg(long, value_name = "N", default_value_t = crate::shard::DEFAULT_RECONCILE_EVERY)]
    pub shard_reconcile_every: u32,

    /// Delete scopes (account, table and region) whose last OK sweep is older than this many
    /// days, with their rows. Off by default.
    #[arg(long, value_name = "DAYS")]
    pub forget_scopes_older_than_days: Option<u32>,

    /// Memory budget for COPY row batches in flight, in MiB. Chains reserve it in 256 KiB
    /// steps before a page is decoded. HTTP response bodies are separately capped at 64 MiB
    /// on the wire and after decompression per connection; that memory is not counted here.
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
            .field("include", &self.include)
            .field("endpoint_override", &self.endpoint_override)
            .field("ca_file", &self.ca_file)
            .field("max_connections", &self.max_connections)
            .field("reuse_connections", &self.reuse_connections)
            .field("deadline_secs", &self.deadline_secs)
            .field("request_timeout_secs", &self.request_timeout_secs)
            .field("chain_budget_secs", &self.chain_budget_secs)
            .field("json_report", &self.json_report)
            .field("no_db", &self.no_db)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "<redacted>"),
            )
            .field("writers", &self.writers)
            .field("keep", &self.keep)
            .field("shard_pages", &self.shard_pages)
            .field("shards", &self.shards)
            .field("name_shards", &self.name_shards)
            .field("shard_reconcile_every", &self.shard_reconcile_every)
            .field(
                "forget_scopes_older_than_days",
                &self.forget_scopes_older_than_days,
            )
            .field("max_buffer_mb", &self.max_buffer_mb)
            .field("pg_ca_file", &self.pg_ca_file)
            .finish()
    }
}
