mod aws;
mod ledger;
mod lifecycle;
mod limits;
mod model;
mod service;

#[cfg(test)]
mod offline_tests;

#[cfg(test)]
mod sdk_tests;

use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use aws_types::SdkConfig;
use clap::{Args, Parser, Subcommand};
use tokio::signal::unix::{SignalKind, signal};
use tokio_util::sync::CancellationToken;

use crate::{
    aws::{Aws, OperatorMode},
    lifecycle::Action,
    model::{Counts, Kind, Manifest},
    service::Quotas,
};

const MAX_MANIFEST_BYTES: u64 = 16 * 1024;

#[derive(Parser)]
#[command(
    version,
    about = "Provision and remove inert inventory benchmark fixtures directly through the AWS Rust SDK"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a new manifest and SQLite ledger without contacting AWS.
    Plan(Plan),
    /// Print the manifest and exact resource names without contacting AWS.
    Render { manifest: PathBuf },
    /// Report durable resource counts by service and state without contacting AWS.
    Status { manifest: PathBuf },
    /// Create or resume the fixture and verify the service inventories.
    Apply(Live),
    /// Delete only the manifest's tagged resources and verify absence.
    Destroy(Live),
}

#[derive(Args)]
struct Plan {
    manifest: PathBuf,
    #[arg(long)]
    account: String,
    #[arg(long)]
    region: String,
    /// IAM role name assumed by the named fixture profile.
    #[arg(long)]
    operator_role: String,
    #[command(flatten)]
    counts: Counts,
    /// Existing same-account Step Functions execution role ARN.
    #[arg(long)]
    sfn_role: Option<String>,
    /// Existing same-account Lambda execution role ARN.
    #[arg(long)]
    lambda_role: Option<String>,
}

#[derive(Args)]
struct Live {
    manifest: PathBuf,
    /// Explicit named AWS profile for the fixture operator.
    #[arg(long)]
    profile: String,
    /// Use the manifest account's root session for at most two resources per service.
    #[arg(long)]
    root_smoke: bool,
    /// Use the manifest account's root session for this exact fixture ID.
    #[arg(long, conflicts_with = "root_smoke")]
    root_fixture_id: Option<String>,
    /// Maximum concurrent resource workflows per enabled service.
    #[arg(long, default_value_t = 128, value_parser = clap::value_parser!(u16).range(1..=512))]
    parallelism: u16,
    /// Approved Step Functions create (apply) or delete (destroy) refill rate.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=10_000))]
    sfn_write_rps: u32,
    /// Approved Step Functions create/delete token bucket capacity.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=10_000))]
    sfn_write_burst: u32,
    /// Approved Step Functions ListTagsForResource refill rate.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=10_000))]
    sfn_tag_rps: u32,
    /// Approved Step Functions ListTagsForResource token bucket capacity.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=10_000))]
    sfn_tag_burst: u32,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    dispatch(Cli::parse().command, aws::fixture_config).await
}

async fn dispatch(
    command: Command,
    load_sdk: impl AsyncFnOnce(&str, &str) -> Result<SdkConfig>,
) -> Result<()> {
    match command {
        Command::Plan(args) => tokio::task::spawn_blocking(move || write_manifest(args)).await?,
        Command::Render { manifest } => render(&manifest),
        Command::Status { manifest } => {
            tokio::task::spawn_blocking(move || status(&manifest)).await?
        }
        Command::Apply(args) => live(args, Action::Apply, load_sdk).await,
        Command::Destroy(args) => live(args, Action::Destroy, load_sdk).await,
    }
}

fn write_manifest(args: Plan) -> Result<()> {
    let plan = Manifest::new(
        args.account,
        args.region,
        args.operator_role,
        args.counts,
        args.sfn_role,
        args.lambda_role,
    )?;
    let mut contents = serde_json::to_vec_pretty(&plan)?;
    contents.push(b'\n');
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&args.manifest)
        .with_context(|| format!("creating {} (will not overwrite)", args.manifest.display()))?;
    file.write_all(&contents)?;
    file.sync_all()?;
    let ledger = ledger::seed(&args.manifest, &plan)?;
    println!(
        "{}: planned {} resources in {}",
        plan.id,
        plan.total(),
        args.manifest.display()
    );
    println!("SQLite ledger: {}", ledger.display());
    Ok(())
}

fn read_manifest(file: &File, path: &Path) -> Result<Manifest> {
    anyhow::ensure!(
        file.metadata()?.len() <= MAX_MANIFEST_BYTES,
        "manifest exceeds {MAX_MANIFEST_BYTES} bytes"
    );
    let plan: Manifest =
        serde_json::from_reader(std::io::BufReader::new(file.take(MAX_MANIFEST_BYTES)))
            .with_context(|| format!("reading {}", path.display()))?;
    plan.validate()?;
    Ok(plan)
}

fn render(path: &Path) -> Result<()> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let plan = read_manifest(&file, path)?;
    let resources = Kind::ALL
        .into_iter()
        .map(|kind| (kind.label(), plan.resources(kind).collect::<Vec<_>>()))
        .collect::<std::collections::BTreeMap<_, _>>();
    #[derive(serde::Serialize)]
    struct Preview<'a> {
        manifest: &'a Manifest,
        resources: std::collections::BTreeMap<&'static str, Vec<String>>,
    }
    let mut output = BufWriter::new(std::io::stdout().lock());
    serde_json::to_writer(
        &mut output,
        &Preview {
            manifest: &plan,
            resources,
        },
    )?;
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

fn status(path: &Path) -> Result<()> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let plan = read_manifest(&file, path)?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &ledger::status(path, &plan)?)?;
    println!();
    Ok(())
}

async fn live(
    args: Live,
    action: Action,
    load_sdk: impl AsyncFnOnce(&str, &str) -> Result<SdkConfig>,
) -> Result<()> {
    let file = File::open(&args.manifest)
        .with_context(|| format!("opening {}", args.manifest.display()))?;
    file.try_lock()
        .context("locking the manifest; another fixture action may be running")?;
    let plan = read_manifest(&file, &args.manifest)?;
    let stop = CancellationToken::new();
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let work = run_live(&args, &plan, action, &stop, load_sdk);
    tokio::pin!(work);
    let result = tokio::select! {
        result = &mut work => result,
        _ = interrupt.recv() => drain(&stop, &mut work).await,
        _ = terminate.recv() => drain(&stop, &mut work).await,
    };
    drop(file); // Keep the lock through the last in-flight SDK call.
    result
}

async fn drain(stop: &CancellationToken, work: impl Future<Output = Result<()>>) -> Result<()> {
    stop.cancel();
    eprintln!("interrupted; stopping new work and draining in-flight requests");
    if let Err(error) = work.await {
        eprintln!("{error:#}");
    }
    bail!("keep the manifest and SQLite ledger; rerun apply or destroy to reconcile")
}

async fn run_live(
    args: &Live,
    plan: &Manifest,
    action: Action,
    stop: &CancellationToken,
    load_sdk: impl AsyncFnOnce(&str, &str) -> Result<SdkConfig>,
) -> Result<()> {
    let quotas = Quotas {
        sfn_write_rps: args.sfn_write_rps,
        sfn_write_burst: args.sfn_write_burst,
        sfn_tag_rps: args.sfn_tag_rps,
        sfn_tag_burst: args.sfn_tag_burst,
    };
    let operator = match args.root_fixture_id.as_deref() {
        Some(id) if id == plan.id => OperatorMode::RootFixture,
        Some(_) => bail!("--root-fixture-id must match the manifest ID exactly"),
        None if args.root_smoke => OperatorMode::RootSmoke,
        None => OperatorMode::AssumedRole,
    };
    aws::check_operator_plan(plan, operator)?;
    let ledger = ledger::Ledger::start(&args.manifest, plan).await?;
    let result = match Aws::connect(plan, &args.profile, operator, stop, load_sdk).await {
        Ok(aws) => {
            lifecycle::run(
                &aws,
                plan,
                stop,
                action,
                usize::from(args.parallelism),
                &quotas,
                &ledger,
            )
            .await
        }
        Err(error) => Err(error).context("pinning the fixture operator with STS"),
    };
    ledger.close().await?;
    result
}
