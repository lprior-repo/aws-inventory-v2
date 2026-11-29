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
    },

    #[command(about = "Run one bounded, read-only PostgreSQL statement using a reader role")]
    Sql(SqlArgs),

    #[command(about = "Read and export native PostgreSQL inventory with bounded keyset pages")]
    Read {
        #[command(subcommand)]
        command: ReadCommand,
    },

    Discover(DiscoverArgs),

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
    #[arg(long)]
    pub database: String,
    pub sql: String,
    #[arg(long, default_value_t = inventory_engine::sql::Bounds::default().rows)]
    pub limit: usize,
}

mod collection;
pub use collection::DiscoverArgs;
pub(crate) fn parse_milli_rps(value: &str) -> Result<u32, String> {
    let value = value.strip_prefix('+').unwrap_or(value);
    let (whole, fraction) = match value.split_once('.') {
        Some((_, "")) => return Err("max-rps decimal fraction is empty".into()),
        Some(parts) => parts,
        None => (value, ""),
    };
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return Err("max-rps must be a decimal rate".into());
    }
    let whole = whole.parse::<u32>().map_err(|error| error.to_string())?;
    let scale: u32 = match fraction.len() {
        0 | 3 => 1,
        1 => 100,
        2 => 10,
        _ => return Err("max-rps supports at most three decimal places".into()),
    };
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u32>().map_err(|error| error.to_string())?
    };
    let milli = whole
        .checked_mul(1_000)
        .zip(fraction.checked_mul(scale))
        .and_then(|(rate, part)| rate.checked_add(part))
        .ok_or_else(|| "max-rps is out of range".to_owned())?;
    if !milli.is_multiple_of(1_000) && milli >= 1_000 {
        return Err("fractional max-rps must be below 1.0".into());
    }
    if !(4..=100_000_000).contains(&milli) {
        return Err("max-rps must be in 0.004..=100000".into());
    }
    Ok(milli)
}

#[cfg(test)]
mod rate_tests {
    use super::parse_milli_rps;

    #[test]
    fn decimal_request_rates_parse_to_exact_milli_rates() -> Result<(), String> {
        assert_eq!(parse_milli_rps("0.5")?, 500);
        assert_eq!(parse_milli_rps("5")?, 5_000);
        assert_eq!(parse_milli_rps("50.000")?, 50_000);
        assert_eq!(parse_milli_rps("+5")?, 5_000);
        ["0.003", "1.5", "5.0001", "100001", "1.", ".5", "-5", "++5"]
            .iter()
            .for_each(|value| assert!(parse_milli_rps(value).is_err()));
        Ok(())
    }
}
#[cfg(test)]
mod admission_tests;
mod sweep;
pub use sweep::SweepArgs;
mod fleet;
pub use fleet::{FleetCommand, FleetEndpointArgs, FleetPlanArgs, FleetSocketArgs, FleetValidateArgs};
#[cfg(feature = "fleet")]
pub use fleet::{FleetDaemonArgs, FleetE2eArgs, FleetResume, FleetRunArgs};

mod serve;
pub use serve::ServeArgs;
mod native_read;
pub use native_read::{ReadCommand, ReadMode, ReadProjection, ReadSourceArgs};
