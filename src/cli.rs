use clap::{Args, Parser, Subcommand};
use std::{path::PathBuf, str::FromStr};

#[derive(Clone, PartialEq, Eq)]
pub struct SecretUrl(String);

pub(crate) fn parse_partition(value: &str) -> anyhow::Result<inventory_fleet_core::Partition> {
    use inventory_fleet_core::Partition;
    match value {
        "aws" => Ok(Partition::Aws),
        "aws-cn" => Ok(Partition::AwsCn),
        "aws-us-gov" => Ok(Partition::AwsUsGov),
        _ => anyhow::bail!("invalid partition"),
    }
}

impl SecretUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for SecretUrl {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("<redacted>")
    }
}

impl std::fmt::Display for SecretUrl {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("<redacted>")
    }
}

impl FromStr for SecretUrl {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.trim().is_empty() {
            return Err("URL must not be empty");
        }
        Ok(Self(value.to_owned()))
    }
}

pub use native_read::ReadConnectionArgs;

#[derive(Parser)]
#[command(
    version,
    about = "Bounded AWS inventory collection with PostgreSQL storage and FalkorDB projection"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Catalog {
        #[arg(
            long,
            conflicts_with = "tag_sources",
            help = "Show the compiled model catalog counts (default)"
        )]
        models: bool,
        #[arg(long, help = "List resource kinds with no catalogued tag source")]
        tag_sources: bool,
        #[arg(
            long,
            requires = "tag_sources",
            conflicts_with_all = ["models", "database_env", "database"],
            help = "Also check stored resource types against their tag sources; fails when any stored type has none"
        )]
        stored: bool,
        #[arg(
            long,
            requires = "stored",
            value_name = "NAME",
            help = "Read the PostgreSQL reader URL from NAME (defaults to INVENTORY_READER_DATABASE_URL)"
        )]
        database_env: Option<String>,
        #[arg(
            long,
            requires = "stored",
            conflicts_with_all = ["database_env", "models"],
            help = "PostgreSQL reader URL; prefer --database-env so the password stays out of the process list"
        )]
        database: Option<SecretUrl>,
        #[cfg(feature = "sweep")]
        #[arg(long, conflicts_with_all = ["models", "tag_sources"], help = "Audit cold request costs for every callable catalog plan")]
        cold_costs: bool,
        #[cfg(feature = "sweep")]
        #[arg(
            long,
            requires = "cold_costs",
            help = "Join inventory_timing text trace to the cold cost report"
        )]
        trace: Option<PathBuf>,
    },

    #[command(about = "Run one bounded, read-only PostgreSQL statement using a reader role")]
    Sql(SqlArgs),

    #[command(about = "List, inspect, and run bundled samples and inventory library questions")]
    Query {
        #[command(subcommand)]
        command: QueryCommand,
    },

    #[command(about = "Read and export native PostgreSQL inventory with bounded keyset pages")]
    Read {
        #[command(subcommand)]
        command: ReadCommand,
    },

    #[command(about = "Export identified deployments from a native inventory records file")]
    Deployed {
        #[arg(long)]
        input: PathBuf,
        #[arg(long, default_value = "catalog/aws-api.catalog")]
        catalog: PathBuf,
    },

    #[command(about = "Rebuild a FalkorDB graph from the stored inventory, with no AWS calls")]
    RebuildGraph {
        #[arg(
            long,
            env = "INVENTORY_REBUILD_DATABASE",
            hide_env_values = true,
            help = "PostgreSQL inventory writer URL; prefer INVENTORY_REBUILD_DATABASE so the password stays out of the process list"
        )]
        database: SecretUrl,
        #[arg(long, default_value = "catalog/aws-api.catalog")]
        catalog: PathBuf,
        #[arg(
            long,
            env = "INVENTORY_REBUILD_GRAPH_URL",
            hide_env_values = true,
            help = "FalkorDB graph URL; prefer INVENTORY_REBUILD_GRAPH_URL so credentials stay out of the process list"
        )]
        graph_url: SecretUrl,
        #[arg(long)]
        graph_name: String,
    },

    Sweep(SweepArgs),
    #[command(about = "Plan, validate, and execute bounded multi-account PostgreSQL inventory")]
    Fleet {
        #[command(subcommand)]
        command: FleetCommand,
    },
    #[command(about = "Serve bounded read-only local MCP tools over stdio")]
    Mcp(McpArgs),
    Serve(ServeArgs),
    #[command(
        about = "Draw stored resources and their relationships as a diagram, with no AWS calls"
    )]
    Map(MapArgs),
    #[command(
        about = "List the resources an infrastructure-as-code file declares, with no AWS calls"
    )]
    Iac {
        #[command(subcommand)]
        command: IacCommand,
    },
    #[command(
        about = "Total a local AWS CUR 2.0 export per currency, account, region and charge category, with no AWS calls"
    )]
    Cost(CostArgs),
    #[command(
        about = "Write the stored inventory as one new .snap file for local as-of queries, with no AWS calls"
    )]
    Snapshot(SnapshotArgs),
    #[command(
        about = "Write one client report (JSON, a CSV bundle or a PDF) from one inventory source, with optional cost and query sections, with no AWS calls"
    )]
    Report(ReportArgs),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportFormat {
    Json,
    Csv,
    Pdf,
}

#[derive(Args, Debug)]
pub struct ReportArgs {
    #[arg(long, value_enum)]
    pub format: ReportFormat,
    #[arg(
        long,
        value_name = "PATH",
        help = "New file (.json, .pdf) or new directory (csv) in an existing directory; never replaced"
    )]
    pub output: PathBuf,
    #[arg(
        long,
        value_name = "PATH",
        help = "Catalog file; must equal the inventory's reviewed catalog"
    )]
    pub catalog: PathBuf,
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["history_dir", "as_of_local_ms"],
        required_unless_present = "history_dir",
        help = "Environment variable holding a PostgreSQL reader URL: read one snapshot of the inventory"
    )]
    pub database_env: Option<String>,
    #[arg(
        long,
        value_name = "DIR",
        requires = "as_of_local_ms",
        help = "Directory of .snap files written by aws-inventory snapshot"
    )]
    pub history_dir: Option<PathBuf>,
    #[arg(
        long,
        value_name = "MS",
        requires = "history_dir",
        allow_negative_numbers = true,
        help = "Use the latest .snap file at or before this local time (epoch milliseconds)"
    )]
    pub as_of_local_ms: Option<i64>,
    #[arg(
        long,
        value_name = "ID",
        help = "Report one account; required above 4,096 resources or scopes"
    )]
    pub account: Option<String>,
    #[arg(
        long,
        value_name = "DIR",
        requires = "period",
        help = "CUR 2.0 export directory: add the cost section (all accounts)"
    )]
    pub cur_dir: Option<PathBuf>,
    #[arg(long, value_parser = parse_period, requires = "cur_dir", help = "Billing period, YYYY-MM")]
    pub period: Option<String>,
    #[arg(
        long = "query",
        value_name = "ID",
        help = "Inventory library question to answer (Q11..Q205); repeat for more, at most 16; needs --database-env"
    )]
    pub queries: Vec<String>,
    #[arg(long, requires = "history_dir", default_value = "aws", value_parser = ["aws", "aws-cn", "aws-us-gov"])]
    pub partition: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum CostFormat {
    Json,
    Csv,
}

#[derive(Args, Debug)]
#[command(
    about = "One billing period of a CUR 2.0 Parquet export as a cost report on standard output"
)]
pub struct CostArgs {
    #[arg(
        long,
        help = "Export directory holding data/BILLING_PERIOD=... and metadata/BILLING_PERIOD=..."
    )]
    pub cur_dir: PathBuf,
    #[arg(long, value_parser = parse_period, help = "Billing period, YYYY-MM")]
    pub period: String,
    #[arg(
        long,
        value_name = "NAME",
        help = "Environment variable holding a PostgreSQL reader URL; adds a candidate match of bill lines against stored resources"
    )]
    pub database_env: Option<String>,
    #[arg(long, value_enum, default_value_t = CostFormat::Json)]
    pub format: CostFormat,
}

fn parse_period(
    value: &str,
) -> Result<String, inventory_assessment::finance::cur_line::CurParseError> {
    inventory_assessment::finance::cur_line::BillingPeriod::parse(value)
        .map(|period| period.as_str().to_owned())
}

#[derive(Args, Debug)]
pub struct SnapshotArgs {
    #[arg(
        long,
        default_value = "INVENTORY_READER_DATABASE_URL",
        help = "Environment variable holding the PostgreSQL reader URL"
    )]
    pub database_env: String,
    #[arg(
        long,
        default_value = "catalog/aws-api.catalog",
        help = "Catalog file; must equal the inventory's reviewed catalog"
    )]
    pub catalog: PathBuf,
    #[arg(long, help = "Directory of .snap files that sql --local-history reads")]
    pub history_dir: PathBuf,
    #[arg(long, default_value = "aws", value_parser = ["aws", "aws-cn", "aws-us-gov"])]
    pub partition: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum MapFormat {
    Svg,
    Mermaid,
    Drawio,
    Html,
}

#[derive(Args, Debug)]
#[command(about = "One stored scope drawn as a diagram on standard output")]
pub struct MapArgs {
    #[arg(
        long,
        default_value = "INVENTORY_READER_DATABASE_URL",
        help = "Environment variable holding the PostgreSQL reader URL"
    )]
    pub database_env: String,
    #[arg(long, value_parser = parse_account, help = "AWS account to draw")]
    pub account: String,
    #[arg(long, help = "Only this region")]
    pub region: Option<String>,
    #[arg(long, help = "Only this resource kind, such as AWS::EC2::Subnet")]
    pub kind: Option<String>,
    #[arg(long, value_enum, default_value_t = MapFormat::Svg)]
    pub format: MapFormat,
    #[arg(long, default_value_t = 500, value_parser = clap::value_parser!(u16).range(1..=2000), help = "Refuse scopes with more resources than this")]
    pub max_resources: u16,
    #[arg(long, default_value_t = 30_000, value_parser = clap::value_parser!(u64).range(100..=300_000))]
    pub statement_timeout_ms: u64,
}

fn parse_account(value: &str) -> Result<String, inventory_core::inventory::InventoryError> {
    inventory_core::inventory::AccountId::parse(value).map(|account| account.as_str().to_owned())
}

#[derive(Subcommand, Debug)]
pub enum IacCommand {
    #[command(about = "Resources declared in a CloudFormation JSON template")]
    Cloudformation {
        #[arg(long)]
        template: PathBuf,
    },
    #[command(about = "Resources recorded in a Terraform or OpenTofu state file")]
    Terraform {
        #[arg(long)]
        state: PathBuf,
    },
    #[command(about = "Resources recorded in a Pulumi stack export")]
    Pulumi {
        #[arg(long)]
        export: PathBuf,
    },
}

#[derive(Args, Debug)]
#[command(
    about = "Bounded, read-only MCP server using local PostgreSQL inventory and bundled queries"
)]
pub struct McpArgs {
    #[command(flatten)]
    pub connection: ReadConnectionArgs,
}

#[derive(Subcommand)]
pub enum QueryCommand {
    #[command(about = "List the bundled sample queries and the inventory library questions")]
    List,
    #[command(about = "Show a query definition and its validated plan hash")]
    Show {
        #[arg(value_name = "QUERY", help = "Query ID (Q1, Q11) or exact query name")]
        query: String,
    },
    #[command(
        about = "Execute a bundled sample offline, or a library question against stored inventory"
    )]
    Execute {
        #[arg(
            value_name = "QUERY",
            help = "Query ID (Q1, Q11) or exact query name (sample_resources, ailib01.identifiers)"
        )]
        query: String,
        #[arg(
            long,
            value_name = "NAME",
            help = "Environment variable holding the PostgreSQL reader URL (library questions)"
        )]
        database_env: Option<String>,
        #[arg(long, value_name = "ACCOUNT", help = "Only this 12-digit account")]
        account: Option<String>,
        #[arg(long, value_name = "REGION", help = "Only this region (or global)")]
        region: Option<String>,
    },
}

#[derive(Args, Debug)]
#[command(about = "A bounded PostgreSQL statement and its reader connection")]
pub struct SqlArgs {
    #[arg(
        long,
        conflicts_with = "database_env",
        help = "PostgreSQL reader URL; prefer --database-env so the password stays out of the process list"
    )]
    pub database: Option<SecretUrl>,
    #[arg(
        long,
        value_name = "NAME",
        help = "Read the URL from NAME (defaults to INVENTORY_READER_DATABASE_URL)"
    )]
    pub database_env: Option<String>,
    #[arg(
        value_name = "SQL",
        help = "One read-only PostgreSQL statement or bounded local snapshot query [default: newest 50 resources]"
    )]
    pub sql: Option<String>,
    #[arg(long, default_value_t = inventory_engine::sql::Bounds::default().rows)]
    pub limit: usize,
    #[arg(long, conflicts_with_all = ["database", "database_env"], help = "Query top-level .snap files in this caller-selected local directory")]
    pub history_dir: Option<PathBuf>,
    #[arg(long, requires = "history_dir", conflicts_with_all = ["database", "database_env"], value_parser = clap::value_parser!(i64).range(0..=i64::MAX), help = "Local epoch milliseconds for an as-of query")]
    pub as_of_local_ms: Option<i64>,
    #[arg(long, requires = "history_dir", default_value_t = 0, allow_negative_numbers = true, value_parser = clap::value_parser!(i32).range(-50_400..=50_400), help = "Fixed offset east of UTC used only to normalize local request time")]
    pub timezone_offset_seconds: i32,
    #[arg(
        long,
        requires = "history_dir",
        help = "Catalog file matching the supplied local snapshots"
    )]
    pub history_catalog: Option<PathBuf>,
    #[arg(
        long,
        requires = "history_dir",
        help = "Restrict local snapshot query to this AWS account"
    )]
    pub account: Option<String>,
    #[arg(
        long,
        requires = "history_dir",
        help = "Restrict local snapshot query to this AWS region"
    )]
    pub region: Option<String>,
    #[arg(
        long,
        requires = "history_dir",
        help = "Explicitly authorize querying the caller-selected local file set"
    )]
    pub local_history: bool,
    #[arg(long, requires = "history_dir", default_value = "aws", value_parser = ["aws", "aws-cn", "aws-us-gov"])]
    pub partition: String,
}

#[cfg(test)]
mod admission_tests;
mod sweep;
pub use sweep::SweepArgs;
mod fleet;
pub use fleet::{
    FleetCommand, FleetEndpointArgs, FleetPlanArgs, FleetSocketArgs, FleetValidateArgs,
};
#[cfg(feature = "fleet")]
pub use fleet::{FleetDaemonArgs, FleetE2eArgs, FleetResume, FleetRunArgs};
#[cfg(unix)]
pub use fleet::{FleetReportArgs, FleetSubmitArgs};

mod serve;
pub use serve::ServeArgs;
mod native_read;
pub use native_read::{ReadCommand, ReadMode, ReadProjection, ReadSourceArgs};
