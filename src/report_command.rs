pub(crate) mod args;
pub(crate) mod decision;
pub(crate) mod estate;
pub(crate) mod pipeline;
pub(crate) mod queries;
pub(crate) mod render;
pub(crate) mod scopes;
pub(crate) mod source;
mod waste;

use crate::cli::ReportArgs;
use crate::signal_watcher::{INTERRUPTED, interruptible};
use args::SourceArg;
use aws_inventory::{catalog, cost_command};
#[cfg(test)]
use decision::Reason;
#[cfg(test)]
use inventory_assessment::report::delivery::path::DeliveryError;
use inventory_assessment::{
    query::q03::QueryBudget,
    report::{
        delivery::path::{publish_bundle_new, publish_report_new},
        pdf::publish_pdf_new,
    },
    snapshot::SnapshotIdentity,
};
use pipeline::{AssemblyInputs, RenderedOutput, Run, publication_refusal};
use std::io::Write;
#[cfg(test)]
use std::path::Path;
use std::process::ExitCode;
use tokio_util::sync::CancellationToken;

fn now_ms() -> anyhow::Result<i64> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(i64::try_from(elapsed.as_millis())?)
}

pub(super) async fn run(options: ReportArgs) -> anyhow::Result<(String, ExitCode)> {
    let cancel = CancellationToken::new();
    let published = interruptible(&cancel, Box::pin(report(&options, &cancel))).await?;
    match published {
        Ok(path) => Ok((pipeline::format_published(&path), ExitCode::SUCCESS)),
        Err(_) if cancel.is_cancelled() => anyhow::bail!(INTERRUPTED),
        Err(refusal) => {
            let (stdout, stderr, code) = pipeline::refused_exit(&refusal);
            writeln!(std::io::stderr().lock(), "{stderr}")?;
            Ok((stdout, code))
        }
    }
}

macro_rules! refuse_on {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(refusal) => return Ok(Err(refusal)),
        }
    };
}

async fn report(options: &ReportArgs, cancel: &CancellationToken) -> Run<std::path::PathBuf> {
    let parsed = refuse_on!(pipeline::parse_request(options)?);
    let catalog_bytes = catalog::read_catalog(&options.catalog)?;
    let runtime = refuse_on!(pipeline::prepare_catalog(
        &catalog_bytes,
        &parsed.request.queries
    )?);
    let target_exists = std::fs::symlink_metadata(&parsed.target).is_ok();
    let parent_is_dir = parsed.request.output.parent.is_dir();
    refuse_on!(pipeline::check_output_target(
        &parsed.target,
        target_exists,
        &parsed.request.output.parent,
        parent_is_dir,
    )?);
    let export = match (&options.cur_dir, &options.period) {
        (Some(dir), Some(period)) => {
            let export =
                refuse_on!(cost_command::read_export(dir, period).map_err(pipeline::cost_refusal));
            refuse_on!(pipeline::validate_cost_export(&export));
            Some((export, period.as_str()))
        }
        _ => None,
    };
    let plans = refuse_on!(pipeline::prepare_scope_plans(&runtime));
    let account = parsed.request.account.as_ref();
    let source =
        refuse_on!(read_source(parsed.source, options, &runtime, &plans, account, cancel).await?);
    let selection = refuse_on!(pipeline::select_estate(
        &source,
        &catalog_bytes,
        &plans,
        account
    ));
    let entries = match (&source.contract, parsed.request.queries.is_empty()) {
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
                queries::answer_all(
                    &inputs,
                    &parsed.request.queries,
                    QueryBudget::default(),
                    cancel,
                )
                .await?
            ))
        }
        (None, false) => anyhow::bail!("queries need a database source"),
    };
    let rendered = refuse_on!(pipeline::assemble_report(&AssemblyInputs {
        format: parsed.format,
        runtime: &runtime,
        source: &source,
        selection: &selection,
        account,
        export: export
            .as_ref()
            .map(|(item_export, period)| (item_export, *period)),
        queries: entries.as_deref(),
    })?);
    let parent = &parsed.request.output.parent;
    let name = parsed.request.output.name.as_str();
    let published = match rendered {
        RenderedOutput::Json { prepared, limits } => {
            publish_report_new(parent, name, prepared, limits)
        }
        RenderedOutput::Pdf { bytes } => {
            publish_pdf_new(parent, name, &bytes).map_err(pipeline::pdf_publication_error)
        }
        RenderedOutput::Csv {
            prepared,
            limits,
            names,
        } => publish_bundle_new(parent, name, &prepared, limits, &names),
    };
    match published {
        Ok(_) => Ok(Ok(parsed.target)),
        Err(error) => publication_refusal(error, &parsed.target),
    }
}

async fn read_source(
    source_arg: SourceArg<'_>,
    options: &ReportArgs,
    runtime: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plans: &scopes::Plans,
    account: Option<&inventory_core::inventory::AccountId>,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<source::Source, decision::Refusal>> {
    match source_arg {
        SourceArg::Database(name) => {
            let url = refuse_on!(pipeline::require_database_url(
                name,
                std::env::var(name).ok(),
            ));
            Ok(source::read_database(&url, runtime, plans, account, now_ms).await?)
        }
        SourceArg::History(dir, as_of) => {
            let identity = SnapshotIdentity::for_catalog(
                crate::cli::parse_partition(&options.partition)?,
                runtime,
            );
            let context = source::HistoryContext {
                catalog: runtime,
                plans,
                account,
                cancel,
            };
            Ok(source::read_history(dir, as_of, &identity, &context))
        }
    }
}

#[cfg(test)]
mod tests;
