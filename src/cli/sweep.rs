use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct SweepArgs {
    #[arg(
        long,
        env = "INVENTORY_SWEEP_DATABASE",
        hide_env_values = true,
        help = "PostgreSQL inventory writer URL"
    )]
    pub database: super::SecretUrl,
    #[arg(
        long,
        default_value_t = 32,
        value_parser = clap::value_parser!(u32).range(1..=64),
        help = "Maximum PostgreSQL connections for the sweep writer (1 to 64; default: 32)"
    )]
    pub database_max_connections: u32,
    #[arg(
        long,
        help = "Commit individual pages directly instead of using the bounded group writer"
    )]
    pub direct_page_commits: bool,
    #[arg(long, default_value = "catalog/aws-api.catalog")]
    pub catalog: PathBuf,
    #[arg(
        long = "service",
        help = "Select a whole callable service or service:Operation, retaining dependencies"
    )]
    pub services: Vec<String>,
    #[arg(
        long,
        help = "Refresh per-resource details even when the listing already supplies the resource identity"
    )]
    pub details: bool,
    #[arg(long)]
    pub profile: Option<String>,
    #[arg(long)]
    pub region: Option<String>,
    #[arg(long, requires = "ca_bundle")]
    pub endpoint: Option<String>,
    #[arg(long, requires = "endpoint")]
    pub ca_bundle: Option<PathBuf>,
    #[arg(long, conflicts_with_all = ["endpoint", "ca_bundle", "profile"], help = "Bounded local tab-separated region, HTTPS loopback endpoint, CA file, and generated credentials file routes")]
    pub regional_emulators: Option<PathBuf>,
    #[arg(
        long,
        value_parser = clap::value_parser!(u64).range(1..=30_000),
        help = "Combined DNS, TCP and TLS setup deadline in milliseconds (1 to 30000, default 3000). Values above 5000 also extend the default SDK upload and download stall grace. The 30-second operation deadline still applies"
    )]
    pub connect_timeout_ms: Option<u64>,
    #[arg(
        long,
        env = "INVENTORY_SWEEP_IDLE_TIMEOUT_MS",
        value_parser = clap::value_parser!(u64).range(1..=90_000),
        help = "Idle lifetime for pooled connections in milliseconds (1 to 90000; default: 90000)"
    )]
    pub idle_timeout_ms: Option<u64>,
    #[arg(
        long,
        env = "INVENTORY_SWEEP_POOL_IDLE_PER_HOST",
        help = "Optional idle connection limit per endpoint (default unlimited)"
    )]
    pub pool_idle_per_host: Option<usize>,
    #[arg(long, env = "INVENTORY_SWEEP_GRAPH_URL", hide_env_values = true)]
    pub graph_url: Option<super::SecretUrl>,
    #[arg(long, default_value = "aws_inventory")]
    pub graph_name: String,
    #[arg(long, default_value_t = inventory_core::DEFAULT_MAX_PAGES)]
    pub max_pages: u32,
    #[arg(long)]
    pub account_execution_workers: Option<usize>,
    #[arg(
        help = "Bound outstanding pages across all workers, including staged successors (default unlimited)",
        long
    )]
    pub max_in_flight_pages: Option<std::num::NonZeroU16>,
    #[arg(
        long,
        value_parser = clap::value_parser!(u32).range(1..=1_000_000),
        help = "Largest page size to ask for. Without it every enumeration asks for the most items its model allows. A value below a service's own minimum is rejected by that service and fails the scope"
    )]
    pub max_page_size: Option<u32>,
    #[arg(long)]
    pub resume: bool,
    #[arg(
        long,
        help = "Wait for the projection outbox to drain before exiting. When graph delivery is still pending after this option is set, the process exits with a distinct non-zero status instead of claiming success for collection alone"
    )]
    pub drain: bool,
    #[arg(
        long,
        default_value_t = 0,
        help = "Slice timeout in seconds. When set, this sweep invocation runs for at most this duration, then stops and leaves remaining work for the next slice. Use with --resume to continue an incomplete sweep. Useful for Lambda packaging and bounded-duration invocations"
    )]
    pub slice_timeout: u64,
    #[arg(
        long,
        help = "Force a full graph rebuild on this invocation. Clears the existing graph and replays the entire outbox. Use after target identity changes, graph corruption, or when the projection generation has drifted from the inventory"
    )]
    pub rebuild: bool,
    #[cfg(feature = "memory-shadow")]
    #[arg(
        long,
        help = "Experimental, fresh-account volatile collection with one atomic PostgreSQL publication; staged work is lost if the process exits before publication"
    )]
    pub memory_shadow: bool,
    #[cfg(feature = "memory-shadow")]
    #[arg(
        long,
        default_value_t = 50_000,
        help = "Logical work item ceiling per queue, seed, and staged section for --memory-shadow (up to 50000 per section)"
    )]
    pub memory_shadow_max_items: usize,
    #[cfg(feature = "memory-shadow")]
    #[arg(
        long,
        default_value_t = 268_435_456,
        help = "Total logical payload ceiling split across queue, seed and staged data for --memory-shadow (3 bytes to 512 MiB; not an RSS limit)"
    )]
    pub memory_shadow_max_bytes: usize,
}

impl SweepArgs {
    #[cfg(any(test, feature = "sweep"))]
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.database_max_connections == 1 && self.graph_url.is_some() {
            return Err("--database-max-connections must be at least 2 when --graph-url is set");
        }
        #[cfg(feature = "memory-shadow")]
        if self.memory_shadow
            && (self.direct_page_commits
                || self.resume
                || self.slice_timeout > 0
                || !(1..=50_000).contains(&self.memory_shadow_max_items)
                || !(3..=536_870_912).contains(&self.memory_shadow_max_bytes))
        {
            return Err(
                "--memory-shadow requires a fresh unbounded invocation and valid memory bounds",
            );
        }
        Ok(())
    }
}

impl std::fmt::Debug for SweepArgs {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SweepArgs")
            .field("database", &"<redacted>")
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::SweepArgs;
    use clap::{Parser, error::ErrorKind};

    #[derive(Parser, Debug)]
    struct Cli {
        #[command(flatten)]
        sweep: SweepArgs,
    }

    #[test]
    fn regional_emulators_and_explicit_profile_are_mutually_exclusive() {
        for opts in [
            ["--regional-emulators", "routes.tsv", "--profile", "example"],
            ["--profile", "example", "--regional-emulators", "routes.tsv"],
        ] {
            let parsed =
                Cli::try_parse_from(["test", "--database", "unused"].into_iter().chain(opts));
            assert!(matches!(parsed, Err(error) if error.kind() == ErrorKind::ArgumentConflict));
        }
    }

    #[test]
    fn regional_emulators_and_explicit_profile_remain_independently_selectable() {
        for flag in ["--regional-emulators", "--profile"] {
            let parsed = Cli::try_parse_from(["test", "--database", "unused", flag, "example"]);
            assert!(parsed.is_ok());
        }
    }
}
