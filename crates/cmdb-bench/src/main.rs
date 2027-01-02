#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

#[cfg(test)]
mod pipeline_test_catalog;
#[cfg(test)]
mod pipeline_tests;
use generate::generate;
use measure::measure;
use pipeline::BenchDatabase;
use std::error::Error;
use std::future::Future;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::pin::Pin;

mod compare;
mod error;
mod generate;
#[cfg(feature = "desktop")]
mod layout;
mod measure;
mod open;
mod suite;
#[cfg(all(feature = "collector", unix))]
mod sweep;

#[cfg(all(test, not(all(feature = "collector", unix))))]
mod sweep {
    mod args;
    mod gate;
    mod proxy {
        mod series;
    }
    mod summary;
    mod table;
}

mod pipeline;
mod pipeline_fixture;
mod pipeline_native;
mod pipeline_oracle;
#[cfg(test)]
mod tests;

const USAGE: &str = "usage: cmdb-bench suite --help | generate <postgres-url> <catalog> <accounts> <resources-per-account> | measure <postgres-url> | pipeline <postgres-url> <compiled-catalog> <pages-per-scope> <rows-per-page:0..1000> <concurrency:1..64> [<loopback-redis-url> <fresh-cmdb_bench_graph>] | sql-batch <postgres-url> <compiled-catalog> <rows-per-page:1..97> <batches-per-size> <copy-min-rows> | sql-trickle <postgres-url> <compiled-catalog> <rows-per-page:1..97> <pages:1..256> <batch-pages:1..256> <arrival-us:1..1000000> <flush-us:1..1000000> | sweep --collector <path> --profile thin|full|proxy [--runs <1..100>] [--gate performance] [--database-only] [--require-under-ms <positive-ms>] [--proxy latency_ms=<n>,rps=<n>] [--idle-timeout-ms <1..90000>] [--pool-idle-per-host <n>] [--out <file>] [--catalog <file>] [--work <empty-dir>] [--service <recipe>]... [--server container|native|managed] [--volume named|bind|native-disk] [--build release|debug] | layout <target-nodes:1..4000000> | open --catalog <file> | compare <before> <after>";
const MAX_RESOURCES: usize = 10_000_000;

#[derive(Debug)]
enum Command {
    Pipeline(pipeline::Workload),
    SqlBatch(pipeline::BatchWorkload),
    SqlTrickle(pipeline::TrickleWorkload),
    #[cfg(all(feature = "collector", unix))]
    Sweep(sweep::args::SweepArgs),
    Suite(suite::Command),
    Open(open::OpenArgs),
    Compare(compare::CompareArgs),
    Generate {
        target: BenchDatabase,
        catalog: PathBuf,
        accounts: usize,
        per_account: usize,
    },
    Measure {
        target: BenchDatabase,
    },
    #[cfg(feature = "desktop")]
    Layout(layout::LayoutArgs),
}

fn required(args: &mut impl Iterator<Item = String>) -> Result<String, Box<dyn Error>> {
    args.next().ok_or_else(|| USAGE.into())
}

fn parse_count(text: &str) -> Result<usize, Box<dyn Error>> {
    let value = text.parse::<usize>()?;
    if value == 0 {
        return Err(USAGE.into());
    }
    Ok(value)
}

fn parse_command(mut args: impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    match required(&mut args)?.as_str() {
        "generate" => parse_generate(&mut args),
        "measure" => parse_measure(&mut args),
        "pipeline" => parse_pipeline(&mut args),
        "sql-batch" => parse_sql_batch(&mut args),
        "sql-trickle" => parse_sql_trickle(&mut args),
        #[cfg(all(feature = "collector", unix))]
        "sweep" => Ok(Command::Sweep(sweep::args::parse(&mut args)?)),
        #[cfg(not(unix))]
        "sweep" => Err("sweep command requires Unix".into()),
        "suite" => Ok(Command::Suite(
            suite::parse(args).map_err(|error| error.to_string())?,
        )),
        #[cfg(feature = "desktop")]
        "layout" => Ok(Command::Layout(layout::parse(&mut args)?)),
        "open" => Ok(Command::Open(open::parse(&mut args)?)),
        "compare" => Ok(Command::Compare(compare::parse_args(&mut args)?)),
        _ => Err(USAGE.into()),
    }
}

fn parse_generate(args: &mut impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    let target = BenchDatabase::parse(&required(args)?)?;
    let catalog = PathBuf::from(required(args)?);
    let accounts = parse_count(&required(args)?)?;
    let per_account = parse_count(&required(args)?)?;
    if accounts
        .checked_mul(per_account)
        .filter(|total| *total <= MAX_RESOURCES)
        .is_none()
    {
        return Err(USAGE.into());
    }
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(Command::Generate {
        target,
        catalog,
        accounts,
        per_account,
    })
}

fn parse_measure(args: &mut impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    let target = BenchDatabase::parse(&required(args)?)?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(Command::Measure { target })
}

fn parse_pipeline(args: &mut impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    let database = BenchDatabase::parse(&required(args)?)?;
    let catalog = PathBuf::from(required(args)?);
    let pages = parse_count(&required(args)?)?;
    let rows = required(args)?.parse::<usize>()?;
    let concurrency = parse_count(&required(args)?)?;
    let graph = args
        .next()
        .map(|endpoint| -> Result<_, Box<dyn Error>> {
            Ok(pipeline_native::Target {
                endpoint,
                graph: required(args)?,
            })
        })
        .transpose()?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let workload = pipeline::Workload {
        database,
        catalog,
        pages,
        rows,
        concurrency,
        same_account: false,
        tagged: true,
        graph,
    };
    workload.validate().map_err(|error| error.to_string())?;
    Ok(Command::Pipeline(workload))
}

fn parse_sql_batch(args: &mut impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    let database = BenchDatabase::parse(&required(args)?)?;
    let catalog = PathBuf::from(required(args)?);
    let rows = parse_count(&required(args)?)?;
    let batches = parse_count(&required(args)?)?;
    let copy_min_rows = NonZeroUsize::new(parse_count(&required(args)?)?).ok_or(USAGE)?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let workload = pipeline::BatchWorkload {
        database,
        catalog,
        rows,
        batches,
        copy_min_rows,
    };
    workload.validate().map_err(|error| error.to_string())?;
    Ok(Command::SqlBatch(workload))
}

fn parse_sql_trickle(args: &mut impl Iterator<Item = String>) -> Result<Command, Box<dyn Error>> {
    let database = BenchDatabase::parse(&required(args)?)?;
    let catalog = PathBuf::from(required(args)?);
    let rows = parse_count(&required(args)?)?;
    let pages = parse_count(&required(args)?)?;
    let batch_pages = parse_count(&required(args)?)?;
    let arrival_us = parse_count(&required(args)?)?.try_into()?;
    let flush_us = parse_count(&required(args)?)?.try_into()?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let workload = pipeline::TrickleWorkload {
        database,
        catalog,
        rows,
        pages,
        batch_pages,
        arrival_us,
        flush_us,
    };
    workload.validate().map_err(|error| error.to_string())?;
    Ok(Command::SqlTrickle(workload))
}

fn main() -> Result<std::process::ExitCode, Box<dyn Error>> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run_command())
}

type CommandFuture = Pin<Box<dyn Future<Output = Result<std::process::ExitCode, Box<dyn Error>>>>>;

fn run_command() -> CommandFuture {
    Box::pin(async {
        let mut args = std::env::args().skip(1).peekable();
        let comparing = args.peek().is_some_and(|word| word == "compare");
        let command = match parse_command(args) {
            Ok(command) => command,
            Err(error) if comparing => {
                eprintln!("comparison refused: {error}");
                return Ok(std::process::ExitCode::from(2));
            }
            Err(error) => return Err(error),
        };
        dispatch(command).await
    })
}

fn dispatch(command: Command) -> CommandFuture {
    Box::pin(async move {
        let result = match command {
            #[cfg(all(feature = "collector", unix))]
            Command::Sweep(sweep_args) => benchmark_exit(sweep::run(sweep_args).await),
            Command::Suite(suite_args) => {
                return suite::run(suite_args)
                    .await
                    .map_err(|error| -> Box<dyn Error> { error });
            }
            Command::Open(open_args) => open::run(&open_args).await.map_err(Into::into),
            Command::Compare(compare_args) => {
                return Ok(match compare::run(&compare_args) {
                    Ok(true) => std::process::ExitCode::SUCCESS,
                    Ok(false) => std::process::ExitCode::FAILURE,
                    Err(error) => {
                        eprintln!("comparison refused: {error}");
                        std::process::ExitCode::from(2)
                    }
                });
            }
            Command::Pipeline(workload) => pipeline::run(workload)
                .await
                .map_err(|error| -> Box<dyn Error> { error }),
            Command::SqlBatch(workload) => pipeline::run_batch(&workload)
                .await
                .map_err(|error| -> Box<dyn Error> { error }),
            Command::SqlTrickle(workload) => pipeline::run_trickle(&workload)
                .await
                .map_err(|error| -> Box<dyn Error> { error }),
            Command::Generate {
                target,
                catalog,
                accounts,
                per_account,
            } => generate(target, catalog, accounts, per_account).await,
            Command::Measure { target } => measure(target).await,
            #[cfg(feature = "desktop")]
            Command::Layout(layout_args) => layout::run(&layout_args).map_err(Into::into),
        };
        result.map(|()| std::process::ExitCode::SUCCESS)
    })
}

#[cfg(all(feature = "collector", unix))]
fn benchmark_exit(outcome: error::BenchResult<bool>) -> Result<(), Box<dyn Error>> {
    match outcome? {
        true => Ok(()),
        false => {
            Err("benchmark failed: collector exited nonzero or a measurement regressed".into())
        }
    }
}
