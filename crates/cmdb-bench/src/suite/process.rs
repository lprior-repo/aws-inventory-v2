mod cleanup;

use super::{
    Observation, RunContext, SCHEMA_VERSION, SuiteResult, Workload,
    args::{Options, WorkerOptions},
    manifest::{self, Entry},
    report::{self, CaseResult, Report, Status},
};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    future::Future,
    io::Write,
    path::{Path, PathBuf},
    pin::Pin,
    process::{ExitCode, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::process::{Child, Command};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u32,
    entry: Entry,
    options: Options,
    scratch: PathBuf,
}

pub(super) async fn run(mut options: Options) -> SuiteResult<ExitCode> {
    options.catalog = options.catalog.canonicalize()?;
    let mut manifest = manifest::select(&options)?;
    super::budget::validate(&manifest.cases, &options)?;
    let mut environment = report::environment();
    let admin = database_capability(&manifest.cases)?;
    if let Some(present_admin) = &admin {
        environment.database = cleanup::settings(present_admin).await?;
    }
    let provenance = report::provenance(&options.catalog)?;
    let work = prepare(&options.out)?;
    options.out = options.out.canonicalize()?;
    report::write_json(&options.out.join("manifest.json"), &manifest)?;
    manifest::order(&mut manifest.cases, options.seed);
    let started_unix_seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let cancel = CancellationToken::new();
    let mut journal = report::create_exclusive(&options.out.join("results.jsonl"))?;
    let results = execute_all(
        &manifest.cases,
        &options,
        &work,
        admin.as_deref(),
        &cancel,
        &mut journal,
    )
    .await?;
    let counts = report::counts(&manifest, &results)?;
    let success = counts.passed == counts.selected;
    let report = Report {
        schema_version: SCHEMA_VERSION,
        started_unix_seconds,
        options,
        environment,
        provenance,
        counts,
        results,
        limitations: limitations(),
    };
    report::finish(&report)?;
    println!(
        "selected={} passed={} failed={} timed_out={} skipped={} cancelled={} report={}",
        report.counts.selected,
        report.counts.passed,
        report.counts.failed,
        report.counts.timed_out,
        report.counts.skipped,
        report.counts.cancelled,
        report.options.out.join("report.json").display()
    );
    Ok(if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn prepare(out: &Path) -> SuiteResult<PathBuf> {
    std::fs::create_dir_all(out)?;
    if [
        "manifest.json",
        "report.json",
        "results.jsonl",
        "summary.md",
    ]
    .iter()
    .map(|name| out.join(name))
    .any(|path| path.exists())
        || out.join("workers").exists()
    {
        return Err("output directory already contains a run; use a new --out directory".into());
    }
    let work = out.join("workers");
    std::fs::create_dir(&work)?;
    Ok(work.canonicalize()?)
}

fn database_capability(entries: &[Entry]) -> SuiteResult<Option<String>> {
    if entries.iter().any(|entry| entry.workload.needs_database()) {
        Ok(Some(inventory_harness::postgres::admin_url()?))
    } else {
        Ok(None)
    }
}

async fn execute_all(
    entries: &[Entry],
    options: &Options,
    work: &Path,
    admin: Option<&str>,
    cancel: &CancellationToken,
    journal: &mut std::fs::File,
) -> SuiteResult<Vec<CaseResult>> {
    let task = stream::iter(entries.iter().enumerate())
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .try_fold(
            (Vec::with_capacity(entries.len()), journal),
            |(mut results, item_journal), (index, entry)| async move {
                let mut result = if cancel.is_cancelled() {
                    empty(
                        entry.clone(),
                        Status::Cancelled,
                        "not started after cancellation",
                    )
                } else {
                    match execute(entry, options, &work.join(index.to_string()), admin, cancel)
                        .await
                    {
                        Ok(result) => result,
                        Err(error) => empty(
                            entry.clone(),
                            Status::Failed,
                            &redact(&error.to_string(), admin),
                        ),
                    }
                };
                result.error = result.error.map(|reason| redact(&reason, admin));
                result.diagnostics = result
                    .diagnostics
                    .map(|path| path.chars().take(1_024).collect());
                let mut record = serde_json::to_vec(&result)?;
                record.push(b'\n');
                let checksum = base16ct::lower::encode_string(&Sha256::digest(&record));
                item_journal.write_all(&record)?;
                let sync_started = Instant::now();
                item_journal.sync_data()?;
                let journal_sync_ns = sync_started.elapsed().as_nanos();
                eprintln!(
                    "[{}/{}] {:?} {} journal_sync_ns={journal_sync_ns} journal_sha256={checksum}",
                    index.saturating_add(1),
                    entries.len(),
                    result.status,
                    entry.metadata.id
                );
                results.push(result);
                Ok((results, item_journal))
            },
        );
    tokio::pin!(task);
    tokio::select! {
        result = &mut task => result.map(|(results, _)| results),
        signal = shutdown_signal() => {
            signal?;
            cancel.cancel();
            task.await.map(|(results, _)| results)
        }
    }
}

#[cfg(unix)]
async fn shutdown_signal() -> std::io::Result<()> {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result,
        event = terminate.recv() => event.ok_or_else(|| std::io::Error::other("termination signal stream closed")),
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() -> std::io::Result<()> {
    tokio::signal::ctrl_c().await
}

async fn execute(
    entry: &Entry,
    options: &Options,
    scratch: &Path,
    admin: Option<&str>,
    cancel: &CancellationToken,
) -> SuiteResult<CaseResult> {
    std::fs::create_dir(scratch)?;
    let request = Request {
        schema_version: SCHEMA_VERSION,
        entry: entry.clone(),
        options: options.clone(),
        scratch: scratch.to_path_buf(),
    };
    let request_path = scratch.join("request.json");
    let response_path = scratch.join("response.json");
    report::write_json(&request_path, &request)?;
    let started = Instant::now();
    let started_epoch = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut child = spawn(
        &request_path,
        &response_path,
        scratch,
        options.workers,
        admin,
    )?;
    let pid = child.id().ok_or("worker PID unavailable")?;
    let outcome = wait(&mut child, options.timeout_secs, cancel).await;
    let cleaned = if entry.workload.needs_database() && outcome.is_err() {
        Err(
            "worker exit is unconfirmed; database cleanup deferred, retain its registration ledger"
                .into(),
        )
    } else if entry.workload.needs_database() {
        cleanup::databases(
            admin.ok_or("database capability missing")?,
            scratch,
            pid,
            started_epoch,
        )
        .await
    } else {
        Ok(())
    };
    let mut result = match child_result(entry, outcome, &response_path) {
        Ok(result) => result,
        Err(error) => empty(entry.clone(), Status::Failed, &error.to_string()),
    };
    if let Err(error) = validate_worker_result(entry, options, &result) {
        result = empty(entry.clone(), Status::Failed, &error.to_string());
    }
    if let Err(error) = cleaned {
        result.status = Status::Failed;
        result.error = Some(format!(
            "{}; cleanup: {error}",
            result.error.as_deref().unwrap_or("worker completed")
        ));
    }
    result.process_wall_ns = u64::try_from(started.elapsed().as_nanos())?;
    result.diagnostics = Some(scratch.to_string_lossy().into_owned());
    Ok(result)
}

fn spawn(
    request: &Path,
    response: &Path,
    scratch: &Path,
    workers: usize,
    admin: Option<&str>,
) -> SuiteResult<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["suite", "worker", "--request"])
        .arg(request)
        .arg("--response")
        .arg(response)
        .env("TOKIO_WORKER_THREADS", workers.to_string())
        .env_remove("INVENTORY_POSTGRES_URL")
        .stdin(Stdio::null())
        .stdout(report::create_exclusive(&scratch.join("stdout.log"))?)
        .stderr(report::create_exclusive(&scratch.join("stderr.log"))?)
        .kill_on_drop(true);
    if let Some(present_admin) = admin {
        command.env("INVENTORY_POSTGRES_URL", present_admin);
    }
    Ok(command.spawn()?)
}

enum ChildOutcome {
    Exited(std::process::ExitStatus),
    TimedOut,
    Cancelled,
}

async fn wait(
    child: &mut Child,
    seconds: u64,
    cancel: &CancellationToken,
) -> SuiteResult<ChildOutcome> {
    let outcome = tokio::select! {
        status = child.wait() => return Ok(ChildOutcome::Exited(status?)),
        () = tokio::time::sleep(Duration::from_secs(seconds)) => ChildOutcome::TimedOut,
        () = cancel.cancelled() => ChildOutcome::Cancelled,
    };
    child.start_kill()?;
    tokio::time::timeout(Duration::from_secs(15), child.wait())
        .await
        .map_err(|_| "worker did not exit after kill")??;
    Ok(outcome)
}

fn child_result(
    entry: &Entry,
    outcome: SuiteResult<ChildOutcome>,
    response: &Path,
) -> SuiteResult<CaseResult> {
    match outcome {
        Ok(ChildOutcome::TimedOut) => Ok(empty(
            entry.clone(),
            Status::TimedOut,
            "worker exceeded whole-case deadline; killed and reaped",
        )),
        Ok(ChildOutcome::Cancelled) => Ok(empty(
            entry.clone(),
            Status::Cancelled,
            "worker cancelled; killed and reaped",
        )),
        Ok(ChildOutcome::Exited(status)) if response.is_file() => {
            let mut result: CaseResult = report::read_json(response)?;
            if !status.success() && result.status == Status::Passed {
                result.status = Status::Failed;
                result.error = Some(format!("worker exited {status}"));
            }
            Ok(result)
        }
        Ok(ChildOutcome::Exited(status)) => Ok(empty(
            entry.clone(),
            Status::Failed,
            &format!("worker exited {status} without a response"),
        )),
        Err(error) => Ok(empty(entry.clone(), Status::Failed, &error.to_string())),
    }
}

fn validate_worker_result(entry: &Entry, options: &Options, result: &CaseResult) -> SuiteResult {
    if result.entry.workload != entry.workload
        || result.entry.metadata != entry.metadata
        || result.entry.workload_sha256 != entry.workload_sha256
    {
        return Err("worker response has a mismatched scenario identity".into());
    }
    if result.status == Status::Passed {
        if result.samples.len() != options.samples {
            return Err("worker returned an incomplete sample set".into());
        }
        if result.summary.as_ref() != Some(&super::stats::summarize(&result.samples)?) {
            return Err("worker summary does not match raw observations".into());
        }
        validate_case_work(entry, &result.samples)?;
    }
    Ok(())
}

pub(super) fn validate_work(samples: &[Observation]) -> SuiteResult {
    let first = samples.first().ok_or("empty sample set")?;
    for sample in samples {
        sample.validate()?;
        if sample.operations != first.operations || sample.bytes != first.bytes {
            return Err("repetitions completed different amounts of work".into());
        }
    }
    Ok(())
}

pub(super) fn validate_case_work(entry: &Entry, samples: &[Observation]) -> SuiteResult {
    validate_work(samples)?;
    for sample in samples {
        super::budget::validate_observation(&entry.workload, sample)?;
    }
    if matches!(entry.workload, Workload::Cpu(_)) {
        let first = samples.first().ok_or("empty CPU sample set")?;
        if samples
            .iter()
            .any(|sample| sample.counters != first.counters)
        {
            return Err("CPU repetitions completed different semantic work".into());
        }
    }
    Ok(())
}

fn empty(entry: Entry, status: Status, reason: &str) -> CaseResult {
    CaseResult {
        entry,
        status,
        error: Some(reason.into()),
        samples: Vec::new(),
        summary: None,
        resources: report::Resources {
            unavailable_reason: Some("worker did not finish".into()),
            ..Default::default()
        },
        process_wall_ns: 0,
        diagnostics: None,
    }
}

pub(super) async fn worker(options: WorkerOptions) -> SuiteResult<ExitCode> {
    let request: Request = report::read_json(&options.request)?;
    validate_request(&request)?;
    let context = RunContext {
        seed: request.options.seed,
        catalog: request.options.catalog.clone(),
        postgres_admin: std::env::var("INVENTORY_POSTGRES_URL").ok(),
        scratch: request.scratch.clone(),
    };
    let result = measurements(&request, &context).await;
    let mut response = match result {
        Ok(samples) => CaseResult {
            entry: request.entry,
            status: Status::Passed,
            error: None,
            summary: Some(super::stats::summarize(&samples)?),
            samples,
            resources: report::Resources::default(),
            process_wall_ns: 0,
            diagnostics: None,
        },
        Err(error) => empty(
            request.entry,
            Status::Failed,
            &redact(&error.to_string(), context.postgres_admin.as_deref()),
        ),
    };
    response.resources = report::resources();
    let success = response.status == Status::Passed;
    report::write_json(&options.response, &response)?;
    Ok(if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn validate_request(request: &Request) -> SuiteResult {
    super::args::validate(&request.options)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err("unsupported worker schema".into());
    }
    let expected = manifest::select(&request.options)?;
    if !expected.cases.iter().any(|entry| {
        entry.workload == request.entry.workload
            && entry.metadata == request.entry.metadata
            && entry.workload_sha256 == request.entry.workload_sha256
    }) {
        return Err("worker request is not a registered selected workload".into());
    }
    Ok(())
}

fn measurements<'a>(
    request: &'a Request,
    context: &'a RunContext,
) -> Pin<Box<dyn Future<Output = SuiteResult<Vec<Observation>>> + 'a>> {
    Box::pin(async move {
        let total = request
            .options
            .samples
            .checked_add(request.options.warmup)
            .ok_or("sample count overflow")?;
        let samples: Vec<Observation> = stream::iter(0..total)
            .then(|index| async move {
                let sample = observe(&request.entry.workload, context).await?;
                sample.validate()?;
                super::budget::validate_observation(&request.entry.workload, &sample)?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>((index, sample))
            })
            .try_filter_map(|(index, sample)| async move {
                Ok((index >= request.options.warmup).then_some(sample))
            })
            .try_collect()
            .await?;
        validate_case_work(&request.entry, &samples)?;
        Ok(samples)
    })
}

fn observe<'a>(
    workload: &'a Workload,
    context: &'a RunContext,
) -> Pin<Box<dyn Future<Output = SuiteResult<Observation>> + 'a>> {
    Box::pin(async move {
        match workload {
            Workload::Cpu(case) => {
                let case_copy = case.clone();
                let inner_context = RunContext {
                    seed: context.seed,
                    catalog: context.catalog.clone(),
                    postgres_admin: None,
                    scratch: context.scratch.clone(),
                };
                tokio::task::spawn_blocking(move || super::cpu::run(&case_copy, &inner_context))
                    .await
                    .map_err(|error| {
                        if error.is_panic() {
                            "CPU worker panicked"
                        } else {
                            "CPU worker cancelled"
                        }
                    })?
            }
            Workload::Network(case) => super::network::run(case, context).await,
            Workload::Database(case) => super::database::run(case, context).await,
        }
    })
}

fn redact(reason: &str, admin_url: Option<&str>) -> String {
    let Some(admin) = admin_url.filter(|value| !value.is_empty()) else {
        return reason.chars().take(1_024).collect();
    };
    let Ok(url) = url::Url::parse(admin) else {
        return "invalid PostgreSQL URL".into();
    };
    let mut text = reason
        .replace(admin, "[redacted PostgreSQL URL]")
        .replace(url.as_str(), "[redacted PostgreSQL URL]");
    if let Some(authority) = url.as_str().split_once("://").map(|(_, value)| value)
        && let Some((userinfo, _)) = authority
            .split(['/', '?', '#'])
            .next()
            .and_then(|host| host.rsplit_once('@'))
        && !userinfo.is_empty()
    {
        let decoded = percent_encoding::percent_decode_str(userinfo).decode_utf8_lossy();
        for value in [userinfo, decoded.as_ref()] {
            text = text.replace(&format!("{value}@"), "[redacted]@");
        }
    }
    if let Some(password) = url.password().filter(|value| !value.is_empty()) {
        let decoded = percent_encoding::percent_decode_str(password).decode_utf8_lossy();
        text = text
            .replace(password, "[redacted]")
            .replace(decoded.as_ref(), "[redacted]");
    }
    for (_, value) in url
        .query_pairs()
        .filter(|(name, value)| name == "password" && !value.is_empty())
    {
        text = text.replace(value.as_ref(), "[redacted]");
    }
    text.chars().take(1_024).collect()
}

fn limitations() -> Vec<String> {
    ["Scenarios are distinct parameterized workloads; samples and correctness assertions are counted separately.",
     "Hosted CI timings are advisory. A performance regression decision needs a repeat on the same controlled machine.",
     "Operation latency contains actual completed calls with the boundary declared by each workload; batch medians are never labeled request p99. p95 requires 20 observations and p99 requires 100.",
     "Network runs are finite closed-loop jobs through the production Tokio transport, with client and server sharing the worker. They do not measure AWS throttling policy or an open-loop arrival SLO.",
     "Worker RSS is the process lifetime high-water mark including setup and warmup; it excludes PostgreSQL server memory. Allocation counts and hardware performance counters are not collected.",
     "Fresh pools and fresh databases do not imply cold DNS, cold filesystem caches or a cold CPU cache.",
     "A complete account scrape, credential refresh, service-specific SDK serialization and external graph projection require the existing cmdb-bench sweep and fastpath lanes; component cases do not establish an account wall-time bound."]
        .map(str::to_owned).into()
}

#[test]
fn database_errors_hide_decoded_passwords() {
    let url = "postgres://worker:test%21secret@localhost/db";
    let text = redact("worker:test!secret@localhost test%21secret", Some(url));
    assert!(!text.contains("secret"));
    assert!(!text.contains("worker"));
}
