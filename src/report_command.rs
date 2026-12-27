//! `aws-inventory report`: one client report (JSON, a CSV bundle or a PDF)
//! from one inventory source, with optional cost and query sections
//! (specs/tla/client_report/ClientReport.tla). Every decision lives in the
//! pure submodules; this file and `source` are the shell (environment,
//! files, PostgreSQL, clock).

pub(crate) mod args;
pub(crate) mod decision;
pub(crate) mod estate;
pub(crate) mod queries;
pub(crate) mod render;
pub(crate) mod scopes;
pub(crate) mod source;
mod waste;

use crate::cli::{ReportArgs, ReportFormat};
use crate::signal_watcher::{INTERRUPTED, interruptible};
use args::{ArgError, Format, RawRequest, SourceArg};
use aws_inventory::{catalog, cost_command};
use decision::{Reason, Refusal, refuse};
use inventory_assessment::{
    query::q03::QueryBudget,
    report::{
        delivery::path::{DeliveryError, PathError, publish_bundle_new, publish_report_new},
        json::MAX_ASSESSMENT_JSON_BYTES,
        pdf::{PdfError, PdfPublicationError, publish_pdf_new},
    },
    snapshot::SnapshotIdentity,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_fleet_core::Partition;
use std::{path::Path, process::ExitCode};
use tokio_util::sync::CancellationToken;

/// Exit code of a refusal: nothing on standard output, no output written.
const REFUSED: u8 = 3;

fn refused(refusal: &Refusal) -> (String, ExitCode) {
    eprintln!("aws-inventory: report refused: {refusal}");
    (String::new(), ExitCode::from(REFUSED))
}

fn now_ms() -> anyhow::Result<i64> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(i64::try_from(elapsed.as_millis())?)
}

pub(super) async fn run(options: ReportArgs) -> anyhow::Result<(String, ExitCode)> {
    let cancel = CancellationToken::new();
    let published = interruptible(&cancel, report(&options, &cancel)).await?;
    match published {
        Ok(path) => Ok((format!("published {}\n", path.display()), ExitCode::SUCCESS)),
        Err(_) if cancel.is_cancelled() => anyhow::bail!(INTERRUPTED),
        Err(refusal) => Ok(refused(&refusal)),
    }
}

type Run<T> = anyhow::Result<Result<T, Refusal>>;

macro_rules! refuse_on {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(refusal) => return Ok(Err(refusal)),
        }
    };
}

async fn report(options: &ReportArgs, cancel: &CancellationToken) -> Run<std::path::PathBuf> {
    let format = match options.format {
        ReportFormat::Json => Format::Json,
        ReportFormat::Csv => Format::Csv,
        ReportFormat::Pdf => Format::Pdf,
    };
    let source_arg = match (
        &options.database_env,
        &options.history_dir,
        options.as_of_local_ms,
    ) {
        (Some(name), None, None) => SourceArg::Database(name),
        (None, Some(dir), Some(ms)) => SourceArg::History(dir, ms),
        _ => anyhow::bail!("give --database-env, or --history-dir with --as-of-local-ms"),
    };
    let raw = RawRequest {
        format,
        output: &options.output,
        source: source_arg,
        account: options.account.as_deref(),
        queries: &options.queries,
    };
    let request = match args::check_request(&raw) {
        Ok(request) => request,
        Err(ArgError::Usage(message)) => anyhow::bail!(message),
        Err(ArgError::Refused(refusal)) => return Ok(Err(refusal)),
    };
    let catalog_bytes = catalog::read_catalog(&options.catalog)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    refuse_on!(queries::check_subjects(&runtime, &request.queries));
    let target = request.output.parent.join(&request.output.name);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Ok(Err(refuse(
            Reason::OutputExists,
            format!("{} exists; the report never replaces it", target.display()),
        )));
    }
    anyhow::ensure!(
        request.output.parent.is_dir(),
        "--output's directory {} does not exist",
        request.output.parent.display()
    );
    let export = match (&options.cur_dir, &options.period) {
        (Some(dir), Some(period)) => {
            let export = refuse_on!(cost_command::read_export(dir, period).map_err(cost_refusal));
            Some((export, period.as_str()))
        }
        _ => None,
    };
    let bill = match &export {
        Some((export, period)) => {
            let ledger = refuse_on!(cost_command::reconcile(export).map_err(cost_refusal));
            Some((export, ledger, *period))
        }
        None => None,
    };
    let plans = refuse_on!(scopes::plans(&runtime));
    let account = request.account.as_ref();
    let source = match source_arg {
        SourceArg::Database(name) => {
            let Some(url) = std::env::var(name).ok().filter(|url| !url.is_empty()) else {
                return Ok(Err(refuse(
                    Reason::DbUnavailable,
                    format!("set {name} to a PostgreSQL reader URL"),
                )));
            };
            refuse_on!(source::read_database(&url, &runtime, &plans, account, now_ms).await?)
        }
        SourceArg::History(dir, as_of) => {
            let partition = match options.partition.as_str() {
                "aws" => Partition::Aws,
                "aws-cn" => Partition::AwsCn,
                "aws-us-gov" => Partition::AwsUsGov,
                _ => {
                    return Ok(Err(refuse(
                        Reason::HistoryInvalid,
                        "invalid partition".to_owned(),
                    )));
                }
            };
            let identity = SnapshotIdentity::for_catalog(partition, &runtime);
            refuse_on!(source::read_history(
                dir, as_of, &identity, &runtime, &plans, account, cancel
            ))
        }
    };
    let selected = refuse_on!(estate::classify(&source.records, &catalog_bytes, account));
    let counts = refuse_on!(estate::counts(&selected));
    let section_scopes = refuse_on!(scopes::section_scopes(
        &source.rows,
        selected.iter().map(|item| item.key),
        &plans
    ));
    if let Some(reason) = decision::selection_refusal(selected.len(), section_scopes.len()) {
        return Ok(Err(refuse(
            reason,
            format!(
                "the selection holds {} resources and {} scopes; one section holds at most {} of each: split the report with --account",
                selected.len(),
                section_scopes.len(),
                decision::MAX_SCOPES
            ),
        )));
    }
    let entries = match (&source.contract, request.queries.is_empty()) {
        (_, true) => None,
        (Some(contract), false) => {
            let inputs = queries::Inputs {
                catalog: &runtime,
                contract,
                rows: &source.stored,
                records: &source.records,
                account,
            };
            Some(refuse_on!(
                queries::answer_all(&inputs, &request.queries, QueryBudget::default(), cancel)
                    .await?
            ))
        }
        (None, false) => anyhow::bail!("queries need a database source"),
    };
    let cost = match &bill {
        Some((export, ledger, period)) => {
            let stored = estate::stored_keys(&source.records);
            Some(refuse_on!(
                cost_command::cost_report(export, ledger, period, Some(&stored))
                    .map_err(cost_refusal)
            ))
        }
        None => None,
    };
    let observed_at = render::observed_at_ms(&source.identity);
    let waste = match waste::Waste::assess(
        &waste::context(&runtime, &source.records, &source.rows, observed_at),
        account,
        u64::try_from(observed_at)?,
    )? {
        Ok(waste) => waste,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let report = render::Report {
        identity: &source.identity,
        catalog_digest: &source.catalog_digest,
        account,
        selected: &selected,
        counts,
        scopes: &section_scopes,
        waste: &waste,
        cost: cost.as_ref(),
        queries: entries.as_deref(),
    };
    let view = render::build_view(&report, render::source_link(&source.identity))?;
    let parent = &request.output.parent;
    let name = request.output.name.as_str();
    let published = match format {
        Format::Json => {
            let bytes = refuse_on!(render::render_json(&view, &report)?);
            let (prepared, limits) = refuse_on!(render::prepare(
                &[&bytes],
                MAX_ASSESSMENT_JSON_BYTES,
                "JSON"
            )?);
            publish_report_new(parent, name, prepared, limits)
        }
        Format::Pdf => {
            let bytes = refuse_on!(render::render_pdf(&view, &report)?);
            publish_pdf_new(parent, name, &bytes).map_err(|error| match error {
                PdfPublicationError::Delivery(error) => error,
                PdfPublicationError::Bounds(error) => DeliveryError::Bounds(error),
                PdfPublicationError::Pdf(error) => pdf_delivery(error),
            })
        }
        Format::Csv => {
            let files = refuse_on!(render::render_csv(&view, &report)?);
            let bytes = files
                .iter()
                .map(|(_, bytes)| bytes.as_slice())
                .collect::<Vec<_>>();
            let names = files.iter().map(|(name, _)| *name).collect::<Vec<_>>();
            let (prepared, limits) =
                refuse_on!(render::prepare(&bytes, render::MAX_CSV_BYTES, "CSV")?);
            publish_bundle_new(parent, name, &prepared, limits, &names)
        }
    };
    match published {
        Ok(_) => Ok(Ok(target)),
        Err(error) => publication_refusal(error, &target),
    }
}

fn cost_refusal(refusal: cost_command::refusal::Refusal) -> Refusal {
    refuse(
        Reason::CostRefused,
        format!("{}: {}", refusal.reason.code(), refusal.detail),
    )
}

/// A PDF the publisher rejects: over its byte cap, or not a rendered PDF.
fn pdf_delivery(error: PdfError) -> DeliveryError {
    DeliveryError::Io(std::io::Error::other(error.to_string()))
}

/// `Rename` and `SyncDir`: an existing entry (also one another process
/// created meanwhile) is `output_exists`; a failure after the rename is
/// indeterminate and no success is reported; any other is `io_failed`.
fn publication_refusal(error: DeliveryError, target: &Path) -> Run<std::path::PathBuf> {
    let detail = format!("{}: {error}", target.display());
    match error {
        // The requested name is one component under a canonical directory, so
        // the symbolic link can only be the output entry itself.
        DeliveryError::TargetExists
        | DeliveryError::Path(PathError::NonFileTarget | PathError::SymlinkComponent) => {
            Ok(Err(refuse(Reason::OutputExists, detail)))
        }
        DeliveryError::PublicationIndeterminate(_) => Err(anyhow::anyhow!(
            "{detail}; the output may exist but its durability is not confirmed"
        )),
        DeliveryError::Bounds(_) => Ok(Err(refuse(Reason::OutputTooLarge, detail))),
        _ => Ok(Err(refuse(Reason::IoFailed, detail))),
    }
}

#[cfg(test)]
mod tests;
