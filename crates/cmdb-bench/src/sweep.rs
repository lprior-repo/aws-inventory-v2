pub(crate) mod args;
mod bounded;
mod collector;
mod gate;
mod machine;
mod plan;
mod proxy;
mod server;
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
        let binary = inventory_harness::emulator::binary(
            "INVENTORY_EMULATOR_BINARY",
            ".local/runtime/unpacked/opt/aws-emulator/bin/aws-emulator",
        ).map_err(text)?;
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
            let emulator = match inventory_harness::emulator::Emulator::start(
                &binary,
                &directory,
                900,
            ) {
                Ok(emulator) => emulator,
                Err(error) => {
                    let cleanup = stop_regional(&mut started);
                    return match cleanup {
                        Ok(()) => Err(text(error)),
                        Err(cleanup) => Err(format!("{}; cleanup: {cleanup}", text(error))),
                    };
                }
            };
            started.push((region, emulator));
        }
        Ok(Self { regions: started })
    }
}
fn regional_routes(
    stack: &Stack,
    regional: &RegionalStack,
) -> Vec<proxy::RegionUpstream> {
    std::iter::once({
        let home = stack.emulator();
        proxy::RegionUpstream {
            region: "us-east-1".into(),
            endpoint: home.endpoint().to_owned(),
            ca: home.ca_bundle().to_owned(),
            credentials: home.credentials().to_owned(),
        }
    })
    .chain(regional.regions.iter().map(|(region, emulator)| {
        proxy::RegionUpstream {
            region: region.clone(),
            endpoint: emulator.endpoint().to_owned(),
            ca: emulator.ca_bundle().to_owned(),
            credentials: emulator.credentials().to_owned(),
        }
    }))
    .collect()
}

fn uses_regional_emulators(args: &SweepArgs) -> bool {
    args.performance_gate && args.proxy.is_some()
}

fn baseline_route_file<'a>(
    args: &SweepArgs,
    routes: Option<&'a Path>,
) -> Result<Option<&'a Path>, String> {
    if uses_regional_emulators(args) {
        routes
            .map(Some)
            .ok_or_else(|| "strict regional baseline requires all regional emulator routes".into())
    } else {
        Ok(None)
    }
}

fn write_regional_route_file(
    routes: &[proxy::RegionUpstream],
    home: &str,
    work: &Path,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(work).map_err(text)?;
    let rows = routes.iter().try_fold(String::new(), |mut rows, route| {
        let ca_name = format!("{}-ca.pem", route.region);
        let credentials_name = format!("{}-credentials", route.region);
        std::fs::copy(&route.ca, work.join(&ca_name)).map_err(text)?;
        std::fs::copy(&route.credentials, work.join(&credentials_name)).map_err(text)?;
        rows.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            route.region,
            route.endpoint,
            ca_name,
            credentials_name,
        ));
        Ok::<_, String>(rows)
    })?;
    let contents = format!("home\t{home}\n{rows}");
    let route_file = work.join("regional-emulators.tsv");
    std::fs::write(&route_file, contents).map_err(text)?;
    Ok(route_file)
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
    let regional = match args.proxy {
        Some(_) if uses_regional_emulators(args) => Some(
            RegionalStack::start(stack, &work.join("baseline-regional-emulators")).await?,
        ),
        _ => None,
    };
    let regional_routes = match regional.as_ref() {
        Some(regional) => match write_regional_route_file(
            &regional_routes(stack, regional),
            "us-east-1",
            &work.join("baseline-regional-routes"),
        ) {
            Ok(path) => Some(path),
            Err(error) => return combine(Err(error), regional.finish()),
        },
        None => None,
    };
    let baseline_routes = baseline_route_file(args, regional_routes.as_deref())?;
    let database = match TestDatabase::create(admin).await.map_err(text) {
        Ok(database) => database,
        Err(error) => {
            let cleanup = regional.map_or(Ok(()), RegionalStack::finish);
            return combine(Err(error), cleanup);
        }
    };
    let outcome = async {
        server::enforce_synchronous_commit(admin, database.name()).await?;
        let command = collector_command(
            args,
            plan,
            stack,
            &database,
            None,
            baseline_routes,
        );
        collector::sweep_target(
            command,
            &work.join("baseline.log"),
            cancel,
            args.database_only,
        )
        .await?;
        e2e::verify::capture_baseline(database.url(), &work.join("baseline.tsv"))
            .await
            .map_err(text)
    }
    .await;
    let database_cleanup = database.finish().await.map_err(text);
    let regional_cleanup = regional.map_or(Ok(()), RegionalStack::finish);
    combine(outcome, combine(database_cleanup, regional_cleanup))
}

impl Session<'_> {
    async fn measure(&self, admin: &str, counts: (usize, usize)) -> Result<bool, String> {
        let runs = stream::iter(0..self.args.runs)
            .map(Ok)
            .try_fold(Vec::new(), |mut runs, index| async move {
                runs.push(self.run_once(admin, index).await?);
                Ok::<_, String>(runs)
            })
            .await?;
        let first = runs.first().ok_or("no runs")?;
        let settings = first.settings.clone();
        if runs.iter().any(|run| run.settings != settings) {
            return Err("server settings changed during benchmark".into());
        }
        let success = runs.iter().all(|run| run.success);
        let cold_scope_coverage_passed = cold_scope_coverage_passed(
            self.args.profile,
            &self.args.services,
            runs.iter().map(|run| run.cold_scope_coverage.is_ok()),
        );
        let cold_scope_coverage = if self.args.profile != args::Profile::Full
            || !self.args.services.is_empty()
        {
            "not applicable".to_owned()
        } else {
            runs.iter()
                .find_map(|run| run.cold_scope_coverage.as_ref().err())
                .map_or_else(
                    || "verified".to_owned(),
                    |error| format!("unverified: {}", error.chars().take(512).collect::<String>()),
                )
        };
        let cold_parity = runs
            .iter()
            .find_map(|run| run.cold_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| format!("unverified: {}", error.chars().take(512).collect::<String>()),
            );
        let cold_parity_passed = runs.iter().all(|run| run.cold_parity.is_ok());
        let applicable_parity_passed = runs.iter().all(|run| run.applicable_parity.is_ok());
        let warm_edge_parity = runs
            .iter()
            .find_map(|run| run.warm_edge_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| format!("unverified: {}", error.chars().take(512).collect::<String>()),
            );
        let seed_parity = runs
            .iter()
            .find_map(|run| run.seed_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| {
                    format!(
                        "unverified: {}",
                        error.chars().take(512).collect::<String>()
                    )
                },
            );
        let acceptance = self.args.performance_gate.then(|| {
            runs.iter().enumerate().try_for_each(|(index, run)| {
                let admitted = run
                    .extras
                    .iter()
                    .find(|(key, _)| *key == "proxy.peak_admissions_10s")
                    .and_then(|(_, value)| *value);
                gate::check(&run.sample.cold, run.sample.cold_wall_ms, admitted)
                    .map_err(|reason| format!("cold run {index} failed: {reason}"))
            })
        });
        let strict_budget = self.args.require_under_ms.map(|limit| {
            runs.iter().all(|run| {
                if self.args.database_only {
                    return database_budget(
                        limit,
                        run.sample.cold_wall_ms,
                        run.success,
                        run.seed_parity.is_ok(),
                        &settings,
                    );
                }
                within_budget(
                    limit,
                    run.sample.cold_wall_ms,
                    run.sample.warm_wall_ms,
                    run.success,
                    run.seed_parity.is_ok(),
                )
            })
        });
        let extras = extra_rows(&runs)?;
        let unavailable = unavailable_headers(&runs);
        let samples = runs.into_iter().map(|run| run.sample).collect::<Vec<_>>();
        let mut rows = table::rows(&samples)?;
        rows.extend(extras);
        let mut headers = self.headers(settings, counts, &seed_parity).await?;
        headers.push(("cold_scope_coverage".into(), cold_scope_coverage));
        headers.push(("cold_seeded_edge_parity".into(), cold_parity));
        headers.push(("warm_seeded_edge_parity".into(), warm_edge_parity));
        headers.extend(unavailable);
        if let (Some(limit), Some(passed)) = (self.args.require_under_ms, strict_budget) {
            headers.push(("sweep.strict_budget_ms".into(), limit.to_string()));
            headers.push(("sweep.budget_passed".into(), passed.to_string()));
        }
        headers.push((
            "collector.success".into(),
            if success { "yes" } else { "no" }.into(),
        ));
        let publishable = server::publishable(&headers);
        headers.push((
            "publishable".into(),
            if publishable {
                "yes"
            } else {
                "not publishable"
            }
            .into(),
        ));
        if !publishable {
            let reasons = headers
                .iter()
                .filter(|(key, _)| {
                    matches!(
                        key.as_str(),
                        "collector.success"
                            | "commit_state"
                            | "server.fsync"
                            | "server.synchronous_commit"
                            | "collector.synchronous_commit"
                            | "seed_fixture_parity"
                            | "collector.sha256"
                            | "os"
                    )
                })
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join("; ");
            headers.push(("publication_reason".into(), reasons));
        }
        if machine::sha256_file(&self.args.collector)? != self.collector_sha256 {
            return Err("collector binary changed during benchmark".into());
        }
        if machine::sha256_file(&self.args.catalog)? != self.catalog_sha256 {
            return Err("catalog snapshot changed during benchmark".into());
        }
        let performance_passed = match acceptance {
            None => true,
            Some(result) => {
                let verdict = result.and_then(|()| {
                    publishable.then_some(()).ok_or_else(|| {
                        "unverified durability, provenance or fixture parity".to_owned()
                    })
                });
                let passed = verdict.is_ok();
                headers.push((
                    "performance_gate".into(),
                    verdict.err().unwrap_or_else(|| "passed".into()),
                ));
                passed
            }
        };
        let passed = ordinary_pass(
            success,
            cold_parity_passed,
            applicable_parity_passed,
            cold_scope_coverage_passed,
            strict_budget,
            performance_passed,
        );
        table::publish(&Table { headers, rows }, self.args.out.as_deref()).await?;
        Ok(passed)
    }
    async fn run_once(&self, admin: &str, index: usize) -> Result<Run, String> {
        let database = TestDatabase::create(admin).await.map_err(text)?;
        let outcome = async {
            server::enforce_synchronous_commit(admin, database.name()).await?;
            self.sample(&database, index).await
        }
        .await;
        let cleanup = database.finish().await.map_err(text);
        combine(outcome, cleanup)
    }
    async fn sample(&self, database: &TestDatabase, index: usize) -> Result<Run, String> {
        let mut connection = server::connect(database.url()).await?;
        let outcome = self
            .sample_connected(database, index, &mut connection)
            .await;
        let cleanup = connection.close().await.map_err(text);
        combine(outcome, cleanup)
    }
    async fn sample_connected(
        &self,
        database: &TestDatabase,
        index: usize,
        connection: &mut sqlx::PgConnection,
    ) -> Result<Run, String> {
        let settings = server::settings(connection).await?;
        let before = server::counters(connection).await?;
        let pristine = e2e::verify::pristine_database(database)
            .await
            .map_err(text)?;
        let (cold, extras) = self.collect(database, index, "cold").await?;
        let after_cold = server::counters(connection).await?;
        let cold_database_bytes = server::database_bytes(connection).await?;
        let (cold_sweep, cold_scope_coverage) = self
            .verify_cold_sweep(database, Some(pristine), &cold.lines.enabled_regions, cold.lines.child_scope_census)
            .await;
        let before_warm = server::counters(connection).await?;
        let (warm, _) = self.collect(database, index, "warm").await?;
        let warm_counters = server::counters(connection).await?.since(before_warm)?;
        let (warm_identity_parity, warm_edge_parity) = match cold_sweep.as_ref() {
            Ok(cold_sweep) => match self.verify_sweep_parts(database, Some(cold_sweep), None).await {
                Ok((_, identity_parity, edge_parity)) => (identity_parity, edge_parity),
                Err(error) => (
                    Err(error.clone()),
                    Err(format!("warm edge check not completed: {error}")),
                ),
            },
            Err(error) => (
                Err(format!("cold sweep evidence could not be verified: {error}")),
                Err("warm edge check not completed because cold evidence was unavailable".into()),
            ),
        };
        let success = cold.succeeded() && warm.succeeded();
        let writer_sync_commit = matching_writer_setting(
            cold.lines.writer_synchronous_commit.as_deref(),
            warm.lines.writer_synchronous_commit.as_deref(),
        );
        let writer_sync_commit_source = if writer_sync_commit == "unverified" {
            "collector did not provide matching writer-pool SHOW results for cold and warm phases"
        } else {
            "supported collector writer-pool SHOW after each sweep; one report query per phase is included in collector wall time"
        };
        let mut settings = settings;
        settings.push(("collector.synchronous_commit".into(), writer_sync_commit));
        settings.push((
            "collector.synchronous_commit_source".into(),
            writer_sync_commit_source.into(),
        ));
        let cold_parity = cold_sweep
            .as_ref()
            .map(|_| ())
            .map_err(ToString::to_string);
        let applicable_parity = cold_sweep
            .as_ref()
            .map(|_| ())
            .map_err(ToString::to_string)
            .and(warm_identity_parity)
            .and(self.verify_counts(database).await);
        let seed_parity = applicable_parity
            .clone()
            .and(cold_scope_coverage.clone())
            .and(warm_edge_parity.clone());
        let sample = table::Sample {
            cold_wall_ms: cold.wall_ms,
            warm_wall_ms: warm.wall_ms,
            cold: cold.lines,
            warm: warm.lines,
            cold_database_bytes,
            cold_wal_bytes: after_cold.since(before)?.wal,
            warm_wal_bytes: warm_counters.wal,
            warm_rows_logged: warm_counters.logged,
            warm_rows_unlogged: warm_counters.unlogged,
        };
        Ok(Run {
            sample,
            extras,
            settings,
            success,
            cold_scope_coverage,
            cold_parity,
            warm_edge_parity,
            applicable_parity,
            seed_parity,
        })
    }

    async fn verify_cold_sweep(
        &self,
        database: &TestDatabase,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
        enabled_regions: &std::collections::BTreeSet<String>,
        child_census: (u64, [u8; 32], [u8; 32]),
    ) -> (Result<String, String>, Result<(), String>) {
        let sweep = self.verify_sweep(database, None, pristine).await;
        let coverage = self
            .verify_cold_scope_coverage(database, sweep.as_ref().ok().map(String::as_str), enabled_regions, child_census)
            .await;
        (sweep, coverage)
    }

    async fn verify_cold_scope_coverage(
        &self,
        database: &TestDatabase,
        cold_sweep: Option<&str>,
        enabled_regions: &std::collections::BTreeSet<String>,
        child_census: (u64, [u8; 32], [u8; 32]),
    ) -> Result<(), String> {
        if self.args.profile != args::Profile::Full || !self.args.services.is_empty() {
            return Ok(());
        }
        let sweep = cold_sweep.ok_or("cold sweep evidence could not be verified")?;
        self.coverage
            .verify_scope_coverage_for_sweep(
                e2e::verify::SweepCoverageInput {
                    database: database.url(),
                    work: self.work,
                    oracle: &self.work.join("oracle.tsv"),
                    home_region: "us-east-1",
                    sweep,
                    enabled_regions,
                    reported_child_census: child_census,
                },
            )
            .await
            .map_err(text)
    }

    async fn verify_sweep(
        &self,
        database: &TestDatabase,
        previous_sweep: Option<&str>,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
    ) -> Result<String, String> {
        let (sweep, identity, edges) =
            self.verify_sweep_parts(database, previous_sweep, pristine).await?;
        identity?;
        edges?;
        Ok(sweep)
    }

    async fn verify_sweep_parts(
        &self,
        database: &TestDatabase,
        previous_sweep: Option<&str>,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
    ) -> Result<(String, Result<(), String>, Result<(), String>), String> {
        let oracle = self.work.join("oracle.tsv");
        let sweep = e2e::verify::latest_sweep_id(database.url())
            .await
            .map_err(text)?;
        if previous_sweep == Some(sweep.as_str()) {
            return Err("collector did not create a distinct completed sweep".into());
        }
        let (identity_parity, edge_parity) = match pristine {
            Some(pristine) => match e2e::verify::observed_first_sweep(
                database,
                &oracle,
                self.coverage,
                &sweep,
                pristine,
            )
            .await
            {
                Ok(()) => (Ok(()), Ok(())),
                Err(error) => (Err(text(error)), Err("cold sweep did not complete".into())),
            },
            None => match e2e::verify::observed_sweep_parts(
                database.url(),
                &oracle,
                self.coverage,
                &sweep,
            )
            .await
            {
                Ok(e2e::verify::EdgeEvidence::Verified) => (Ok(()), Ok(())),
                Ok(e2e::verify::EdgeEvidence::Unavailable(message)) => (Ok(()), Err(message)),
                Err(error) => (
                    Err(text(error)),
                    Err("warm edge evidence unavailable because sweep identities were not verified".into()),
                ),
            },
        };
        Ok((sweep, identity_parity, edge_parity))
    }

    async fn verify_counts(&self, database: &TestDatabase) -> Result<(), String> {
        e2e::verify::counts(
            database.url(),
            &self.work.join("oracle.tsv"),
            self.baseline,
            self.coverage,
        )
        .await
        .map_err(text)
    }
    async fn collect(
        &self,
        database: &TestDatabase,
        index: usize,
        phase: &str,
    ) -> Result<(collector::Finished, proxy::Extra), String> {
        let log = self.work.join(format!("run-{index}-{phase}.log"));
        match self.args.proxy {
            Some(spec) if uses_regional_emulators(self.args) => {
                let regional = RegionalStack::start(
                    self.stack,
                    &self.work.join(format!("run-{index}-{phase}-regional")),
                )
                .await?;
                let upstreams = regional_routes(self.stack, &regional);
                let regional_outcome = proxy::collect_regional(
                    &upstreams,
                    "us-east-1",
                    spec,
                    &self.work.join(format!("run-{index}-{phase}-proxy")),
                    async |fronts, routes| {
                        let home = fronts.first().ok_or("home regional proxy missing")?;
                        let command = self.command(database, Some(home), Some(routes));
                        proxy::Front::sweep_regional(
                            &fronts,
                            command,
                            &log,
                            self.cancel,
                            self.args.performance_gate && phase == "cold",
                        ).await
                    },
                ).await;
                let cleanup = regional.finish();
                combine(regional_outcome, cleanup)
            }
            Some(spec) => {
                proxy::collect(
                    self.stack.emulator().endpoint(),
                    self.stack.emulator().ca_bundle(),
                    spec,
                    &self.work.join(format!("run-{index}-{phase}-proxy")),
                    async |front| {
                        front
                            .sweep(
                                self.command(database, Some(front), None),
                                &log,
                                self.cancel,
                                false,
                            )
                            .await
                    },
                )
                .await
            }
            None => collector::sweep_target(
                self.command(database, None),
                &log,
                self.cancel,
                self.args.database_only,
            )
            .await
            .map(|finished| (finished, Vec::new())),
        }
    }
    fn command(
        &self,
        database: &TestDatabase,
        front: Option<&proxy::Front>,
        regional_routes: Option<&Path>,
    ) -> tokio::process::Command {
        collector_command(
            self.args,
            &self.plan,
            self.stack,
            database,
            front,
            regional_routes,
        )
    }
    async fn headers(
        &self,
        settings: Vec<(String, String)>,
        counts: (usize, usize),
        seed_parity: &str,
    ) -> Result<Vec<(String, String)>, String> {
        let mut headers = machine::headers(&e2e::workspace_root());
        let proxy = self.args.proxy.map_or_else(
            || "none".into(),
            |spec| format!("latency_ms={},rps={}", spec.latency_ms, spec.rps),
        );
        headers.extend([
            ("profile".into(), self.args.profile.name().into()),
            (
                "sweep.target".into(),
                if self.args.database_only {
                    "postgres"
                } else {
                    "postgres+graph"
                }
                .into(),
            ),
            (
                "sweep.regions".into(),
                args::region_filter(self.args).unwrap_or("all-enabled").into(),
            ),
            ("runs".into(), self.args.runs.to_string()),
            ("server_kind".into(), self.args.server.clone()),
            ("volume".into(), self.args.volume.clone()),
            ("build".into(), self.args.build.clone()),
            (
                "collector.binary".into(),
                self.args.collector.display().to_string(),
            ),
            ("collector.sha256".into(), self.collector_sha256.to_owned()),
            ("seed_fixture_parity".into(), seed_parity.into()),
            (
                "seed_observation_semantics".into(),
                "per_sweep_immediate_check_v2; each invocation must create a distinct completed sweep; latest-seen markers are verified before the next sweep".into(),
            ),
            ("catalog_sha256".into(), self.catalog_sha256.to_owned()),
            (
                "emulator_version".into(),
                inventory_harness::emulator::PINNED_VERSION.into(),
            ),
            ("seed_resources_and_edges".into(), counts.0.to_string()),
            ("seed_steps".into(), counts.1.to_string()),
            ("services".into(), self.plan.services.join(",")),
            ("protocol".into(), "aws-sdk (service-specific)".into()),
            ("proxy".into(), proxy),
            (
                "idle_timeout_ms".into(),
                args::setting_text(self.args.idle_timeout_ms),
            ),
            (
                "pool_idle_per_host".into(),
                args::setting_text(self.args.pool_idle_per_host),
            ),
            (
                "wal_scope".into(),
                "server-wide WAL; concurrent database writes may contribute".into(),
            ),
        ]);
        if self.args.proxy.is_some() {
            append_proxy_headers(&mut headers);
        }
        headers.extend(args::environment_headers(|name| std::env::var(name).ok()));
        headers.extend(settings);
        Ok(headers)
    }
}

fn cold_scope_coverage_passed(
    profile: args::Profile,
    services: &[String],
    mut outcomes: impl Iterator<Item = bool>,
) -> bool {
    profile != args::Profile::Full || !services.is_empty() || outcomes.all(|passed| passed)
}

#[cfg(test)]
mod cold_scope_coverage_tests {
    use super::{args::Profile, cold_scope_coverage_passed};

    #[test]
    fn strict_scope_failure_fails_only_unfiltered_full_runs() {
        assert!(!cold_scope_coverage_passed(
            Profile::Full,
            &[],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Full,
            &["ec2".into()],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Thin,
            &[],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Full,
            &[],
            [true].into_iter(),
        ));
    }
}

fn ordinary_pass(
    success: bool,
    cold_edge_parity: bool,
    applicable_parity: bool,
    cold_scope_coverage: bool,
    strict_budget: Option<bool>,
    performance_passed: bool,
) -> bool {
    success
        && cold_edge_parity
        && applicable_parity
        && cold_scope_coverage
        && strict_budget.unwrap_or(true)
        && performance_passed
}

#[cfg(test)]
mod parity_admission_tests {
    use super::ordinary_pass;

    #[test]
    fn absent_warm_edge_provenance_does_not_hide_applicable_failures() {
        assert!(ordinary_pass(true, true, true, true, None, true));
        assert!(!ordinary_pass(true, false, true, true, None, true));
        assert!(!ordinary_pass(true, true, false, true, None, true));
        assert!(!ordinary_pass(true, true, true, false, None, true));
        assert!(!ordinary_pass(false, true, true, true, None, true));
        assert!(!ordinary_pass(true, true, true, true, Some(false), true));
        assert!(!ordinary_pass(true, true, true, true, None, false));
    }
}

fn matching_writer_setting(cold: Option<&str>, warm: Option<&str>) -> String {
    match (cold, warm) {
        (Some(cold), Some(warm)) if cold == warm => cold.to_owned(),
        _ => "unverified".into(),
    }
}

fn database_budget(
    limit: std::num::NonZeroU64,
    cold_ms: u64,
    success: bool,
    verified: bool,
    settings: &[(String, String)],
) -> bool {
    success
        && verified
        && (1..limit.get()).contains(&cold_ms)
        && [
            "server.fsync",
            "server.synchronous_commit",
            "collector.synchronous_commit",
        ]
        .iter()
        .all(|required| {
            settings
                .iter()
                .any(|(name, value)| name == required && value == "on")
        })
}

fn within_budget(
    limit: std::num::NonZeroU64,
    cold_ms: u64,
    warm_ms: u64,
    success: bool,
    verified: bool,
) -> bool {
    success
        && verified
        && (1..limit.get()).contains(&cold_ms)
        && (1..limit.get()).contains(&warm_ms)
}

#[cfg(test)]
mod writer_setting_tests {
    use super::matching_writer_setting;

    #[test]
    fn only_matching_cold_and_warm_collector_reports_are_verified() {
        assert_eq!(matching_writer_setting(Some("on"), Some("on")), "on");
        assert_eq!(
            matching_writer_setting(Some("on"), Some("off")),
            "unverified"
        );
        assert_eq!(matching_writer_setting(Some("on"), None), "unverified");
        assert_eq!(matching_writer_setting(None, Some("on")), "unverified");
    }

    #[test]
    fn both_phases_need_verified_success_strictly_below_budget() -> Result<(), &'static str> {
        let limit = std::num::NonZeroU64::new(12_000).ok_or("invalid budget")?;
        assert!(super::within_budget(limit, 11_999, 11_999, true, true));
        for invalid in [0, 12_000, 12_001, u64::MAX] {
            assert!(!super::within_budget(limit, invalid, 1, true, true));
            assert!(!super::within_budget(limit, 1, invalid, true, true));
        }
        assert!(!super::within_budget(limit, 1, 1, false, true));
        assert!(!super::within_budget(limit, 1, 1, true, false));
        Ok(())
    }

    #[test]
    fn cold_target_requires_durable_complete_verified_work() -> Result<(), &'static str> {
        let limit = std::num::NonZeroU64::new(12_000).ok_or("limit")?;
        let settings = [
            "server.fsync",
            "server.synchronous_commit",
            "collector.synchronous_commit",
        ]
        .map(|name| (String::from(name), String::from("on")));
        assert!(super::database_budget(limit, 11_999, true, true, &settings));
        for invalid in [0, 12_000, 12_001] {
            assert!(!super::database_budget(
                limit, invalid, true, true, &settings
            ));
        }
        for key in &settings {
            let mut disabled = settings.clone();
            for setting in &mut disabled {
                if key == setting {
                    setting.1 = "off".into();
                }
            }
            assert!(!super::database_budget(limit, 1, true, true, &disabled));
        }
        assert!(!super::database_budget(limit, 1, false, true, &settings));
        assert!(!super::database_budget(limit, 1, true, false, &settings));
        Ok(())
    }
}

#[cfg(test)]
mod regional_baseline_command_tests {
    use super::*;

    #[test]
    fn strict_baseline_requires_measured_route_file_but_diagnostics_do_not() -> Result<(), String> {
        let strict = args::parse(
            &mut [
                "--collector".to_owned(), "collector".to_owned(),
                "--profile".to_owned(), "full".to_owned(),
                "--proxy".to_owned(), "latency_ms=0,rps=2".to_owned(),
                "--gate".to_owned(), "performance".to_owned(),
            ].into_iter(),
        )?;
        let routes = Path::new("regional-emulators.tsv");
        assert_eq!(baseline_route_file(&strict, Some(routes))?, Some(routes));
        assert!(baseline_route_file(&strict, None).is_err());

        let diagnostic = args::parse(
            &mut [
                "--collector".to_owned(), "collector".to_owned(),
                "--profile".to_owned(), "full".to_owned(),
                "--proxy".to_owned(), "latency_ms=0,rps=2".to_owned(),
            ].into_iter(),
        )?;
        assert_eq!(baseline_route_file(&diagnostic, None)?, None);
        Ok(())
    }
}

fn collector_command(
    args: &SweepArgs,
    plan: &plan::Plan,
    stack: &Stack,
    database: &TestDatabase,
    front: Option<&proxy::Front>,
    regional_routes: Option<&Path>,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(&args.collector);
    stack.configure(&mut command);
    let (endpoint, ca) = front.map_or_else(
        || (stack.emulator().endpoint(), stack.emulator().ca_bundle()),
        |proxy| (proxy.endpoint(), proxy.ca_bundle()),
    );
    command
        .arg("sweep")
        .arg("--details")
        .env("INVENTORY_SWEEP_DATABASE", database.url())
        .env("INVENTORY_BENCH_REPORT_WRITER_SYNC_COMMIT", "1")
        .arg("--catalog")
        .arg(&args.catalog)
        .args(["--profile", "default"])
        .args(["--max-pages", "100000"]);
    if let Some(routes) = regional_routes {
        command.arg("--regional-emulators").arg(routes);
    } else {
        command.args(["--endpoint", endpoint]).arg("--ca-bundle").arg(ca);
    }
    if !args.database_only {
        command.args([
            "--graph-url",
            stack.graph().url(),
            "--graph-name",
            database.name(),
        ]);
    }
    args::apply_collector_options(&mut command, args);
    plan.services.iter().for_each(|service| {
        command.args(["--service", service]);
    });
    command
}

#[cfg(test)]
mod snapshot_tests {
    use super::snapshot_catalog;

    #[test]
    fn the_digest_and_later_inputs_use_the_same_catalog_snapshot() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(text)?;
        let source = directory.path().join("source.catalog");
        let work = directory.path().join("work");
        std::fs::create_dir(&work).map_err(text)?;
        std::fs::write(&source, b"catalog bytes").map_err(text)?;

        let (snapshot, digest) = snapshot_catalog(&source, &work)?;
        assert_eq!(std::fs::read(&snapshot).map_err(text)?, b"catalog bytes");
        assert_eq!(digest, super::machine::sha256_hex(b"catalog bytes"));

        std::fs::write(&source, b"replacement bytes").map_err(text)?;
        assert_eq!(std::fs::read(&snapshot).map_err(text)?, b"catalog bytes");
        assert_eq!(super::machine::sha256_file(&snapshot)?, digest);
        Ok(())
    }

    fn text(error: impl std::fmt::Display) -> String {
        error.to_string()
    }
}

fn append_proxy_headers(headers: &mut Vec<(String, String)>) {
    headers.push(("proxy_seed".into(), proxy::seed_header()));
    headers.push((
        "proxy_measurement_semantics".into(),
        "shared_decisions_v1".into(),
    ));
    headers.push((
        "proxy_measurement_phase".into(),
        "cold; warm proxy extras discarded".into(),
    ));
    headers.push((
        "proxy_throughput_scope".into(),
        "aggregate admitted request decisions excluding throttles; per second, rounded down".into(),
    ));
    headers.push((
        "proxy_ramp_scope".into(),
        "aggregate request decisions against one explicitly shared benchmark quota".into(),
    ));
    headers.push((
        "proxy_throttle_scope".into(),
        "aggregate throttles divided by aggregate request decisions after 30 seconds".into(),
    ));
}
fn unavailable_headers(runs: &[Run]) -> Vec<(String, String)> {
    runs.first().into_iter().flat_map(|run| &run.extras).filter_map(|(name, _)| {
        let missing = runs.iter().filter(|run| {
            run.extras.iter().find(|(key, _)| key == name).is_none_or(|(_, value)| value.is_none())
        }).count();
        (missing != 0).then(|| (format!("unavailable.{name}"), format!("{missing} runs: insufficient window, no request decisions, or threshold not reached")))
    }).collect()
}
fn extra_rows(runs: &[Run]) -> Result<Vec<Row>, String> {
    let names = runs
        .first()
        .ok_or("no runs")?
        .extras
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>();
    names
        .into_iter()
        .filter_map(|name| {
            let values = runs
                .iter()
                .map(|run| {
                    run.extras
                        .iter()
                        .find(|(key, _)| *key == name)
                        .and_then(|(_, value)| *value)
                })
                .collect::<Option<Vec<_>>>();
            values.map(|values| table::spread(name, &values))
        })
        .collect()
}
fn combine<T>(outcome: Result<T, String>, cleanup: Result<(), String>) -> Result<T, String> {
    match (outcome, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(cleanup)) => Err(format!("{error}; cleanup: {cleanup}")),
    }
}
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
