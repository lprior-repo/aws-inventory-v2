use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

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
        #[arg(long, help = "PostgreSQL inventory writer URL")]
        database: String,
        #[arg(long, default_value = "catalog/aws-api.catalog")]
        catalog: PathBuf,
        #[arg(long)]
        graph_url: String,
        #[arg(long)]
        graph_name: String,
    },

    Sweep(SweepArgs),
    #[command(about = "Plan, validate, and execute bounded multi-account PostgreSQL inventory")]
    Fleet {
        #[command(subcommand)]
        command: FleetCommand,
    },
    Serve(ServeArgs),
}

#[derive(Args, Debug)]
#[command(about = "A bounded PostgreSQL statement and its reader connection")]
pub struct SqlArgs {
    #[arg(long, conflicts_with = "database_env", help = "PostgreSQL reader URL")]
    pub database: Option<String>,
    #[arg(
        long,
        value_name = "NAME",
        help = "Read the URL from NAME (defaults to INVENTORY_READER_DATABASE_URL)"
    )]
    pub database_env: Option<String>,
    #[arg(
        value_name = "SQL",
        default_value = "SELECT name, kind, region, id FROM inventory.resources ORDER BY account, region, kind, id LIMIT 50",
        help = "One read-only PostgreSQL statement; omit it to browse stored resource IDs"
    )]
    pub sql: String,
    #[arg(long, default_value_t = inventory_engine::sql::Bounds::default().rows)]
    pub limit: usize,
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

mod serve;
pub use serve::ServeArgs;
mod native_read;
pub use native_read::{ReadCommand, ReadMode, ReadProjection, ReadSourceArgs};
