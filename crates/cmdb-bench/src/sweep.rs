pub(crate) mod args;
mod bounded;
mod collector;
mod gate;
mod machine;
mod plan;
mod proxy;
mod report;
mod server;
mod session;
mod signals;
mod summary;
mod table;
use crate::compare::{Row, Table};
use args::SweepArgs;
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_harness::{
    e2e::{self, stack::Stack},
    postgres::{TestDatabase, admin_url},
};
use report::*;
use sqlx::Connection;
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

struct Session<'a> {
    args: &'a SweepArgs,
    collector_sha256: &'a str,
    catalog_sha256: &'a str,
    stack: &'a Stack,
    plan: plan::Plan,
    coverage: &'a e2e::verify::Coverage,
    baseline: &'a e2e::verify::Baseline,
    work: &'a Path,
    cancel: &'a CancellationToken,
}
struct RegionalStack {
    regions: Vec<(String, inventory_harness::emulator::Emulator)>,
}
impl RegionalStack {
    fn finish(self) -> Result<(), String> {
        let mut regions = self.regions;
        stop_regional(&mut regions)
    }

    async fn start(stack: &Stack, work: &Path) -> Result<Self, String> {
        let binary = inventory_harness::e2e::stack::binary(
            "INVENTORY_EMULATOR_BINARY",
            ".local/runtime/unpacked/opt/aws-emulator/bin/aws-emulator",
        )
        .map_err(text)?;
        let enabled = match stack.enabled_regions().await.map_err(text) {
            Ok(regions) => regions,
            Err(error) => return Err(error),
        };
        if !enabled.iter().any(|region| region == "us-east-1") {
            return Err("emulator region discovery omitted home region us-east-1".into());
        }
        let mut started = Vec::new();
        for region in enabled {
            if region == "us-east-1" {
                continue;
            }
            let directory = work.join("regional-emulators").join(&region);
            if let Err(error) = std::fs::create_dir_all(&directory).map_err(text) {
                return match stop_regional(&mut started) {
                    Ok(()) => Err(error),
                    Err(cleanup) => Err(format!("{error}; cleanup: {cleanup}")),
                };
            }
            let emulator =
                match inventory_harness::emulator::Emulator::start(&binary, &directory, 900) {
                    Ok(emulator) => emulator,
                    Err(error) => {
                        let cleanup = stop_regional(&mut started);
                        return match cleanup {
                            Ok(()) => Err(text(error)),
                            Err(failed_cleanup) => {
                                Err(format!("{}; cleanup: {failed_cleanup}", text(error)))
                            }
                        };
                    }
                };
            started.push((region, emulator));
        }
        Ok(Self { regions: started })
    }
}
fn regional_routes(stack: &Stack, regional: &RegionalStack) -> Vec<proxy::RegionUpstream> {
    std::iter::once({
        let home = stack.emulator();
        proxy::RegionUpstream {
            region: "us-east-1".into(),
            endpoint: home.endpoint().to_owned(),
            ca: home.ca_bundle().to_owned(),
            credentials: home.credentials().to_owned(),
        }
    })
    .chain(
        regional
            .regions
            .iter()
            .map(|(region, emulator)| proxy::RegionUpstream {
                region: region.clone(),
                endpoint: emulator.endpoint().to_owned(),
                ca: emulator.ca_bundle().to_owned(),
                credentials: emulator.credentials().to_owned(),
            }),
    )
    .collect()
}

fn uses_regional_emulators(args: &SweepArgs) -> bool {
    args.performance_gate && args.proxy.is_some()
}

fn stop_regional(
    regions: &mut Vec<(String, inventory_harness::emulator::Emulator)>,
) -> Result<(), String> {
    let mut failures = Vec::new();
    for (_, emulator) in regions.drain(..) {
        if let Err(error) = emulator.stop().map_err(text) {
            failures.push(error);
        }
    }
    match failures.len() {
        0 => Ok(()),
        1 => Err(failures.remove(0)),
        _ => Err(failures.join("; ")),
    }
}

struct Run {
    sample: table::Sample,
    extras: proxy::Extra,
    settings: Vec<(String, String)>,
    success: bool,
    cold_scope_coverage: Result<(), String>,
    cold_parity: Result<(), String>,
    warm_edge_parity: Result<(), String>,
    applicable_parity: Result<(), String>,
    seed_parity: Result<(), String>,
}

pub(crate) async fn run(mut args: SweepArgs) -> Result<bool, String> {
    args.collector = args.collector.canonicalize().map_err(text)?;
    let collector_sha256 = machine::sha256_file(&args.collector)?;
    args.catalog = args.catalog.canonicalize().map_err(text)?;
    let admin = admin_url().map_err(text)?;
    let temporary = if args.work.is_none() {
        Some(temporary_work()?)
    } else {
        None
    };
    let work = args
        .work
        .as_deref()
        .or_else(|| temporary.as_ref().map(tempfile::TempDir::path))
        .ok_or("missing work directory")?;
    e2e::prepare_work(work).map_err(text)?;
    let (catalog_snapshot, catalog_sha256) = snapshot_catalog(&args.catalog, work)?;
    args.catalog = catalog_snapshot;
    let mut shutdown = signals::Shutdown::new()?;
    let cancel = shutdown.token();
    shutdown
        .run(async {
            let stack_work = work.to_path_buf();
            let stack = tokio::task::spawn_blocking(move || Stack::start(&stack_work))
                .await
                .map_err(text)?
                .map_err(text)?;
            let outcome = drive(
                &args,
                &collector_sha256,
                &catalog_sha256,
                &stack,
                work,
                &admin,
                &cancel,
            )
            .await;
            let cleanup = tokio::task::spawn_blocking(move || stack.finish())
                .await
                .map_err(text)
                .and_then(|result| result.map_err(text));
            combine(outcome, cleanup)
        })
        .await
}
fn temporary_work() -> Result<tempfile::TempDir, String> {
    let home =
        std::env::var_os("HOME").ok_or("HOME required for default benchmark scratch directory")?;
    let cache = PathBuf::from(home).join(".cache/cmdb-bench");
    std::fs::create_dir_all(&cache).map_err(text)?;
    tempfile::Builder::new()
        .prefix("sweep-")
        .tempdir_in(cache)
        .map_err(text)
}

fn snapshot_catalog(source: &Path, work: &Path) -> Result<(PathBuf, String), String> {
    use std::io::{Read, Write};

    let destination = work.join("catalog.snapshot");
    let mut input = std::fs::File::open(source).map_err(text)?;
    let mut output = tempfile::NamedTempFile::new_in(work).map_err(text)?;
    let limit = u64::try_from(inventory_core::catalog::MAX_CATALOG_BYTES)
        .map_err(|error| error.to_string())?
        .saturating_add(1);
    let copied = std::io::copy(
        &mut std::io::Read::by_ref(&mut input).take(limit),
        output.as_file_mut(),
    )
    .map_err(text)?;
    if copied == 0 || copied >= limit {
        return Err("catalog snapshot is empty or exceeds the size limit".into());
    }
    output.as_file_mut().flush().map_err(text)?;
    let digest = machine::sha256_file(output.path())?;
    output
        .persist_noclobber(&destination)
        .map_err(|error| error.to_string())?;
    Ok((destination, digest))
}

async fn drive(
    args: &SweepArgs,
    collector_sha256: &str,
    catalog_sha256: &str,
    stack: &Stack,
    work: &Path,
    admin: &str,
    cancel: &CancellationToken,
) -> Result<bool, String> {
    if cancel.is_cancelled() {
        return Err("benchmark cancelled before seed".into());
    }
    let workspace = e2e::workspace_root();
    let plan = plan::plan(&workspace, args)?;
    let coverage =
        e2e::verify::Coverage::load(&args.catalog, &plan.seeds, &plan.recipes).map_err(text)?;
    let baseline = prepare_baseline(args, &plan, stack, work, admin, cancel).await?;
    let counts = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err("benchmark cancelled during seed".into()),
        result = plan::seed(&plan, args, stack, work) => result?,
    };
    Session {
        args,
        collector_sha256,
        catalog_sha256,
        stack,
        plan,
        coverage: &coverage,
        baseline: &baseline,
        work,
        cancel,
    }
    .measure(admin, counts)
    .await
}

async fn prepare_baseline(
    args: &SweepArgs,
    plan: &plan::Plan,
    stack: &Stack,
    work: &Path,
    admin: &str,
    cancel: &CancellationToken,
) -> Result<e2e::verify::Baseline, String> {
    let database = TestDatabase::create(admin).await.map_err(text)?;
    let outcome = async {
        server::enforce_synchronous_commit(admin, database.name()).await?;
        if uses_regional_emulators(args) {
            collect_regional_baseline(args, plan, stack, &database, work, cancel).await?;
        } else {
            let command = collector_command(args, plan, stack, &database, None, None);
            collector::sweep_target(
                command,
                &work.join("baseline.log"),
                cancel,
                args.database_only,
            )
            .await?;
        }
        e2e::verify::capture_baseline(database.url(), &work.join("baseline.tsv"))
            .await
            .map_err(text)
    }
    .await;
    let cleanup = database.finish().await.map_err(text);
    combine(outcome, cleanup)
}

async fn collect_regional_baseline(
    args: &SweepArgs,
    plan: &plan::Plan,
    stack: &Stack,
    database: &TestDatabase,
    work: &Path,
    cancel: &CancellationToken,
) -> Result<(), String> {
    let regional = RegionalStack::start(stack, &work.join("baseline-regional-emulators")).await?;
    let upstreams = regional_routes(stack, &regional);
    let spec = args
        .proxy
        .ok_or("strict regional baseline requires proxy settings")?;
    let result = proxy::collect_regional(
        &upstreams,
        "us-east-1",
        spec,
        &work.join("baseline-regional-proxy"),
        async |fronts, route_file| {
            let home = fronts.first().ok_or("home regional proxy missing")?;
            let command =
                collector_command(args, plan, stack, database, Some(home), Some(route_file));
            collector::sweep_target(
                command,
                &work.join("baseline.log"),
                cancel,
                args.database_only,
            )
            .await
            .map(|_| ())
        },
    )
    .await;
    combine(result, regional.finish())
}
