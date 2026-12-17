use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Subcommand)]
pub enum FleetCommand {
    #[command(
        about = "Generate a canonical fleet plan from account IDs or complete Organizations output"
    )]
    Plan(FleetPlanArgs),
    #[command(
        about = "Validate a plan and prepare its catalog without AWS calls or database writes"
    )]
    Validate(FleetValidateArgs),
    #[command(
        about = "Execute a fleet plan using shared transport and fenced PostgreSQL account leases"
    )]
    Run(FleetRunArgs),
    #[command(
        about = "Collect, drain durable writes, verify SQL reads, and export selected accounts"
    )]
    E2e(FleetE2eArgs),
    #[command(about = "Keep a catalog and fleet runner warm behind a local durable job socket")]
    Daemon(FleetDaemonArgs),
    #[command(about = "Submit the daemon's prepared plan without reloading the catalog")]
    Submit(FleetSubmitArgs),
    #[command(about = "Read daemon status or one durable job")]
    Status(FleetStatusArgs),
    #[command(about = "Read a bounded page of durable jobs")]
    Jobs(FleetPageArgs),
    #[command(about = "Persist cancellation for one job")]
    Cancel(FleetJobArgs),
    #[command(about = "Read a bounded page of durable job events")]
    Events(FleetPageArgs),
    #[command(about = "Stream and verify a report into a new file")]
    Report(FleetReportArgs),
    #[command(about = "Stop admission, finish the active job, and exit")]
    Drain(FleetSocketArgs),
    #[command(about = "Prune a bounded set of terminal jobs and their idempotency history")]
    Prune(FleetPruneArgs),
    #[command(
        about = "Create a private local-control token file without replacing an existing file"
    )]
    Token {
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Debug, Args)]
pub struct FleetPlanArgs {
    #[arg(
        long,
        help = "TOML file with accounts = [...] or PascalCase Accounts entries with Id, State/Status, and optional NextToken"
    )]
    pub accounts: PathBuf,
    #[arg(long)]
    pub home_region: String,
    #[arg(long, default_value = "aws", value_parser = ["aws", "aws-cn", "aws-us-gov"])]
    pub partition: String,
    #[arg(long, help = "Role name or path present in every target account")]
    pub role_name: Option<String>,
    #[arg(long)]
    pub source_profile: Option<String>,
    #[arg(
        long,
        requires = "role_name",
        help = "Environment variable containing the role external ID"
    )]
    pub external_id_env: Option<String>,
    #[arg(
        long = "region",
        help = "Restrict collection to these enabled regions; default is all enabled"
    )]
    pub regions: Vec<String>,
    #[arg(
        long = "service",
        help = "Catalog service or service:Operation selector, retaining dependencies"
    )]
    pub services: Vec<String>,
    #[arg(
        long,
        help = "Optional bounded TOML BudgetSpec; without it, host-derived shared page memory and worker defaults apply"
    )]
    pub budget: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct FleetValidateArgs {
    #[arg(long, help = "Reusable fleet plan in TOML format")]
    pub plan: PathBuf,
    #[arg(long, default_value = "catalog/aws-api.catalog")]
    pub catalog: PathBuf,
    #[arg(long, default_value_t = 0)]
    pub shard_index: u16,
    #[arg(long, default_value_t = 1)]
    pub shard_count: u16,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum FleetResume {
    Fresh,
    #[default]
    IfPresent,
    Required,
}

#[derive(Debug, Args)]
pub struct FleetRunArgs {
    #[command(flatten)]
    pub input: FleetValidateArgs,
    #[arg(
        long,
        default_value = "INVENTORY_DATABASE_URL",
        help = "Name of the environment variable containing the PostgreSQL URL"
    )]
    pub database_env: String,
    #[arg(long, default_value_t = 8, value_parser = clap::value_parser!(u32).range(1..=64))]
    pub database_connections: u32,
    #[arg(long, default_value_t = 300_000, value_parser = clap::value_parser!(u64).range(1..=3_600_000), help = "Deadline for each database initialization/catalog validation stage")]
    pub database_startup_timeout_ms: u64,
    #[arg(long)]
    pub copy_min_rows: Option<std::num::NonZeroUsize>,
    #[arg(
        long,
        conflicts_with = "direct_page_commits",
        help = "TOML limits for bounded PostgreSQL group commits; defaults apply when omitted"
    )]
    pub writer_options: Option<PathBuf>,
    #[arg(
        long,
        help = "Commit each page directly for controlled comparison with group commits"
    )]
    pub direct_page_commits: bool,
    #[arg(long, default_value_t = 4_194_304, value_parser = clap::value_parser!(u32).range(1..=16_777_216), help = "Aggregate retained quota keys; quiescent entries expire safely under pressure")]
    pub quota_state_entries: u32,
    #[arg(long, value_enum, default_value_t = FleetResume::IfPresent)]
    pub resume: FleetResume,
    #[arg(long, requires = "ca_bundle")]
    pub endpoint: Option<String>,
    #[arg(long, requires = "endpoint")]
    pub ca_bundle: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct FleetE2eArgs {
    #[command(flatten)]
    pub run: FleetRunArgs,
    #[arg(
        long,
        help = "New private directory for CBOR reports and per-account CBOR sequence snapshot exports"
    )]
    pub output_dir: PathBuf,
    #[arg(long, help = "Verify SQL reads without exporting records")]
    pub skip_export: bool,
    #[arg(
        long,
        help = "Reuse existing statistics instead of analyzing resources and tags"
    )]
    pub skip_analyze: bool,
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u32).range(1..=32))]
    pub read_connections: u32,
    #[arg(long, default_value_t = 30_000, value_parser = clap::value_parser!(u64).range(1..=300_000))]
    pub statement_timeout_ms: u64,
    #[arg(long, default_value_t = 300_000, value_parser = clap::value_parser!(u64).range(1..=3_600_000))]
    pub snapshot_max_age_ms: u64,
    #[arg(long, value_enum, conflicts_with = "skip_export")]
    pub export_projection: Option<super::ReadProjection>,
    #[arg(long, conflicts_with = "skip_export")]
    pub export_page_rows: Option<u16>,
    #[arg(long, conflicts_with = "skip_export")]
    pub export_page_bytes: Option<usize>,
    #[arg(long, conflicts_with = "skip_export")]
    pub export_max_rows: Option<u64>,
    #[arg(long, conflicts_with = "skip_export")]
    pub export_max_bytes: Option<u64>,
    #[arg(long, conflicts_with = "skip_export")]
    pub export_max_record_bytes: Option<usize>,
}

#[derive(Debug, Args)]
pub struct FleetDaemonArgs {
    #[command(flatten)]
    pub run: FleetRunArgs,
    #[command(flatten)]
    pub endpoint: FleetEndpointArgs,
    #[arg(long, default_value = "default")]
    pub service_name: String,
    #[arg(long, help = "TOML control queue/lease/report limits")]
    pub control_options: Option<PathBuf>,
    #[arg(long,default_value_t=10000,value_parser=clap::value_parser!(u32).range(0..=100000))]
    pub retain_target_credentials: u32,
}

#[derive(Clone, Debug, Args)]
pub struct FleetSocketArgs {
    #[command(flatten)]
    pub endpoint: FleetEndpointArgs,
    #[arg(long,default_value_t=10000,value_parser=clap::value_parser!(u64).range(10..=3600000))]
    pub request_timeout_ms: u64,
}

#[derive(Clone, Debug, Args)]
pub struct FleetEndpointArgs {
    #[arg(
        long,
        required_unless_present = "address",
        conflicts_with = "address",
        help = "Unix socket in a private existing directory"
    )]
    pub socket: Option<PathBuf>,
    #[arg(
        long,
        requires = "token_file",
        conflicts_with = "socket",
        help = "Numeric loopback TCP address (requires a private token file)"
    )]
    pub address: Option<std::net::SocketAddr>,
    #[arg(long, requires = "address")]
    pub token_file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct FleetSubmitArgs {
    #[command(flatten)]
    pub connection: FleetSocketArgs,
    #[arg(
        long,
        help = "Stable UUID; reuse it after a lost acknowledgment to avoid duplicate jobs"
    )]
    pub idempotency_key: Option<String>,
    #[arg(long, default_value = "")]
    pub label: String,
    #[arg(long,help="Wait for terminal status (seconds)",value_parser=clap::value_parser!(u64).range(1..=604800))]
    pub wait_seconds: Option<u64>,
}

#[derive(Debug, Args)]
pub struct FleetStatusArgs {
    #[command(flatten)]
    pub connection: FleetSocketArgs,
    #[arg(long)]
    pub job: Option<String>,
}

#[derive(Debug, Args)]
pub struct FleetJobArgs {
    #[command(flatten)]
    pub connection: FleetSocketArgs,
    #[arg(long)]
    pub job: String,
}

#[derive(Debug, Args)]
pub struct FleetPageArgs {
    #[command(flatten)]
    pub connection: FleetSocketArgs,
    #[arg(long,default_value_t=0,value_parser=clap::value_parser!(i64).range(0..))]
    pub after: i64,
    #[arg(long,default_value_t=32,value_parser=clap::value_parser!(u16).range(1..=64))]
    pub limit: u16,
}

#[derive(Debug, Args)]
pub struct FleetReportArgs {
    #[command(flatten)]
    pub job: FleetJobArgs,
    #[arg(
        long,
        help = "Raw CBOR map; decode with any RFC 8949 tool; SHA-256 covers the exact bytes"
    )]
    pub output: PathBuf,
}

#[derive(Debug, Args)]
pub struct FleetPruneArgs {
    #[command(flatten)]
    pub connection: FleetSocketArgs,
    #[arg(long,value_parser=clap::value_parser!(i64).range(0..))]
    pub through: i64,
    #[arg(long,default_value_t=32,value_parser=clap::value_parser!(u16).range(1..=64))]
    pub limit: u16,
}
