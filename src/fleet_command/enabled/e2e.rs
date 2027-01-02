mod files;
mod reads;
mod report;

use anyhow::{Context, Result, ensure};
use inventory_read::{ExportOptions, ExportProjection, PageBudget, ReaderOptions};
use std::{
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio_util::sync::CancellationToken;

use crate::cli::{FleetE2eArgs, ReadProjection};
use report::{E2eReport, Status};

pub(crate) fn run(
    options: FleetE2eArgs,
) -> futures_util::future::BoxFuture<'static, Result<ExitCode>> {
    Box::pin(run_owned(options))
}

fn final_status(cancelled: bool, result: &Result<()>, collection_complete: bool) -> Status {
    match (cancelled, result.is_err(), collection_complete) {
        (true, _, _) => Status::Cancelled,
        (false, true, _) => Status::Failed,
        (false, false, true) => Status::Complete,
        (false, false, false) => Status::Partial,
    }
}

fn exit_code(status: Status) -> ExitCode {
    match status {
        Status::Complete => ExitCode::SUCCESS,
        Status::Partial => ExitCode::from(2),
        Status::Cancelled => ExitCode::from(130),
        Status::Running | Status::Failed => ExitCode::FAILURE,
    }
}

async fn run_owned(options: FleetE2eArgs) -> Result<ExitCode> {
    let started = Instant::now();
    let prepared = Prepared::new(&options).await?;
    let mut report = E2eReport::new(&options, &prepared)?;
    files::write_cbor(&prepared.directory, "invocation.cbor", &report).await?;
    let cancel = CancellationToken::new();
    let work = Box::pin(execute(options, &prepared, &cancel, started, &mut report));
    let result = super::with_signal(&cancel, work).await;
    report.phases.total_ms = super::elapsed_ms(started);
    report.status = final_status(cancel.is_cancelled(), &result, report.collection_complete);
    if result.is_ok() {
        report.failed_phase = None;
    }
    let saved = files::finish(&prepared.directory, &report).await;
    let printed = crate::command_output::write_report(&report);
    let published = crate::command_output::settle(saved, printed);
    if let Err(error) = result
        && !cancel.is_cancelled()
    {
        return crate::command_output::settle(
            Err(error.context("end-to-end run failed")),
            published,
        );
    }
    published?;
    Ok(exit_code(report.status))
}

struct Prepared {
    directory: PathBuf,
    database_url: String,
    reader: ReaderOptions,
    export: ExportOptions,
}

impl Prepared {
    async fn new(options: &FleetE2eArgs) -> Result<Self> {
        let reader = ReaderOptions {
            max_connections: options.read_connections,
            acquire_timeout: Duration::from_secs(5),
            statement_timeout: Duration::from_millis(options.statement_timeout_ms),
            max_snapshot_age: Duration::from_millis(options.snapshot_max_age_ms),
        }
        .validate()?;
        let defaults = ExportOptions::default();
        let export = ExportOptions {
            projection: match options.export_projection {
                Some(ReadProjection::Headers) => ExportProjection::Headers,
                Some(ReadProjection::Records) | None => ExportProjection::Records,
            },
            page: PageBudget {
                max_rows: match options.export_page_rows {
                    Some(rows) => rows,
                    None => defaults.page.max_rows,
                },
                max_bytes: match options.export_page_bytes {
                    Some(bytes) => bytes,
                    None => defaults.page.max_bytes,
                },
            },
            max_rows: match options.export_max_rows {
                Some(rows) => rows,
                None => defaults.max_rows,
            },
            max_bytes: match options.export_max_bytes {
                Some(bytes) => bytes,
                None => defaults.max_bytes,
            },
            max_record_bytes: match options.export_max_record_bytes {
                Some(bytes) => bytes,
                None => defaults.max_record_bytes,
            },
            ..defaults
        }
        .validate()?;
        let database_url = std::env::var(&options.run.database_env)
            .with_context(|| format!("set {} to the PostgreSQL URL", options.run.database_env))?;
        super::DatabaseUrl::parse(&database_url)?;
        files::create_directory(&options.output_dir).await?;
        let directory = tokio::fs::canonicalize(&options.output_dir).await?;
        Ok(Self {
            directory,
            database_url,
            reader,
            export,
        })
    }
}

async fn execute(
    options: FleetE2eArgs,
    prepared: &Prepared,
    cancel: &CancellationToken,
    started: Instant,
    report: &mut E2eReport,
) -> Result<()> {
    report.failed_phase = Some("collection");
    let collected = super::execute(options.run, cancel, &mut report.phases.collection).await?;
    report.phases.durable_collection_elapsed_ms = Some(super::elapsed_ms(started));
    report.selected_accounts = collected.accounts.len();
    report.collection_complete = collected.report.complete;
    report.catalog_digest = Some(collected.catalog_digest.clone());
    report.plan_fingerprint = Some(collected.report.plan_fingerprint.clone());
    report.fleet_report =
        Some(files::write_cbor(&prepared.directory, "fleet.cbor", &collected.report).await?);
    ensure!(
        !cancel.is_cancelled(),
        "end-to-end run cancelled after draining collection"
    );
    if !options.skip_analyze {
        report.failed_phase = Some("analyze");
        let phase = Instant::now();
        let analyzed = reads::analyze(prepared, cancel).await;
        report.phases.analyze_ms = super::elapsed_ms(phase);
        analyzed?;
        report.analyzed_tables = vec!["inventory.resources", "inventory.tags"];
    }
    report.failed_phase = Some("sql_readiness");
    let reader = reads::open(prepared, cancel).await?;
    let verified = reads::verify_and_export(
        &reader,
        &collected,
        prepared,
        cancel,
        options.skip_export,
        started,
        report,
    )
    .await;
    let closed = tokio::time::timeout(prepared.reader.acquire_timeout, reader.close()).await;
    verified?;
    report.failed_phase = Some("reader_close");
    closed.context("reader pool close exceeded acquisition timeout")?;
    Ok(())
}

fn unix_ms() -> Result<u64> {
    Ok(u64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
    )?)
}
