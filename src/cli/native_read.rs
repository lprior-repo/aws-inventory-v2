use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Subcommand)]
pub enum ReadCommand {
    #[command(
        about = "Report the oldest observed scopes and latest outcome counts across inventory"
    )]
    Freshness {
        #[command(flatten)]
        connection: ReadConnectionArgs,
        #[arg(long, default_value_t = 25, value_parser = clap::value_parser!(u16).range(1..=1000))]
        limit: u16,
        #[arg(
            help = "Include queued and leased work separately from observed outcome history",
            long
        )]
        include_pending: bool,
    },
    #[command(about = "Read a single stored resource by exact identity")]
    Get(ReadGetArgs),
    #[command(about = "Read one count-free, keyset page of native PostgreSQL inventory")]
    Page(ReadPageArgs),
    #[command(
        about = "Stream a bounded CBOR sequence to a new file, with explicit snapshot or live semantics"
    )]
    Export(ReadExportArgs),
}

#[derive(Debug, Args)]
pub struct ReadConnectionArgs {
    #[arg(long, default_value = "INVENTORY_READER_DATABASE_URL")]
    pub database_env: String,
    #[arg(long,default_value_t=2,value_parser=clap::value_parser!(u32).range(1..=16))]
    pub connections: u32,
    #[arg(long,default_value_t=5000,value_parser=clap::value_parser!(u64).range(100..=60000))]
    pub acquire_timeout_ms: u64,
    #[arg(long,default_value_t=5000,value_parser=clap::value_parser!(u64).range(100..=60000))]
    pub statement_timeout_ms: u64,
    #[arg(long,default_value_t=60000,value_parser=clap::value_parser!(u64).range(1000..=3600000))]
    pub snapshot_max_age_ms: u64,
}

#[derive(Debug, Args)]
pub struct ReadGetArgs {
    #[command(flatten)]
    pub connection: ReadConnectionArgs,
    #[arg(long, value_parser = inventory_core::inventory::AccountId::parse)]
    pub account: inventory_core::inventory::AccountId,
    #[arg(long, value_parser = inventory_core::inventory::Region::parse)]
    pub region: inventory_core::inventory::Region,
    #[arg(long, value_parser = inventory_core::inventory::Kind::parse)]
    pub kind: inventory_core::inventory::Kind,
    #[arg(long, value_parser = inventory_core::inventory::ResourceId::parse)]
    pub id: inventory_core::inventory::ResourceId,
    #[arg(
        long,
        default_value_t = 16777216,
        help = "Maximum retained resource bytes (including tags and metadata)"
    )]
    pub max_record_bytes: usize,
}

#[derive(Debug, Args)]
pub struct ReadSourceArgs {
    #[command(flatten)]
    pub connection: ReadConnectionArgs,
    #[arg(
        long,
        help = "TOML QuerySpec (up to 64 KiB); mutually exclusive with inline filter flags"
    )]
    pub query_file: Option<PathBuf>,
    #[arg(long)]
    pub account: Option<String>,
    #[arg(long)]
    pub region: Option<String>,
    #[arg(long)]
    pub kind: Option<String>,
    #[arg(
        long,
        help = "Literal name or resource-ID substring; SQL wildcards are escaped"
    )]
    pub text: Option<String>,
    #[arg(long)]
    pub tag_key: Option<String>,
    #[arg(long, requires = "tag_key")]
    pub tag_value: Option<String>,
    #[arg(long)]
    pub changed_since_ms: Option<i64>,
    #[arg(long)]
    pub changed_before_ms: Option<i64>,
}

#[derive(Debug, Args)]
pub struct ReadPageArgs {
    #[command(flatten)]
    pub source: ReadSourceArgs,
    #[arg(long)]
    pub after: Option<String>,
    #[arg(long, default_value_t = 256)]
    pub page_rows: u16,
    #[arg(long, default_value_t = 1048576)]
    pub page_bytes: usize,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum ReadMode {
    #[default]
    Snapshot,
    Live,
}
#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum ReadProjection {
    #[default]
    Headers,
    Records,
}

#[derive(Debug, Args)]
pub struct ReadExportArgs {
    #[command(flatten)]
    pub source: ReadSourceArgs,
    #[arg(long)]
    pub output: PathBuf,
    #[arg(long,value_enum,default_value_t=ReadMode::Snapshot)]
    pub mode: ReadMode,
    #[arg(long,value_enum,default_value_t=ReadProjection::Headers)]
    pub projection: ReadProjection,
    #[arg(
        long,
        help = "Resume a live export from its validated adjacent checkpoint"
    )]
    pub resume: bool,
    #[arg(long, default_value_t = 256)]
    pub page_rows: u16,
    #[arg(long, default_value_t = 1048576)]
    pub page_bytes: usize,
    #[arg(long, default_value_t = 10000000)]
    pub max_rows: u64,
    #[arg(long, default_value_t = 1099511627776)]
    pub max_bytes: u64,
    #[arg(long, default_value_t = 16777216)]
    pub max_record_bytes: usize,
}
