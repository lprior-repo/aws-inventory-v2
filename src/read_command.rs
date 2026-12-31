mod query;
mod request;

use anyhow::{Context, Result};
use inventory_read::{QuerySpec, Reader};
use std::{io::Read, process::ExitCode};
use tokio_util::sync::CancellationToken;

use crate::cli::{ReadCommand, ReadSourceArgs};
use crate::command_output::write_report;

pub(super) async fn run(command: ReadCommand) -> Result<ExitCode> {
    let connection = request::connection_args(&command);
    let spec = match request::query_source_args(&command) {
        Some(source) => load_query(source)?,
        None => QuerySpec::default(),
    };
    let url = std::env::var(&connection.database_env)
        .with_context(|| format!("set {} to a PostgreSQL reader URL", connection.database_env))?;
    let reader = Reader::open(&url, request::reader_options(connection)).await?;
    let cancel = CancellationToken::new();
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        &cancel,
        crate::signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "read signal watcher failed"),
    );
    let result = execute(&reader, spec, command, &cancel).await;
    let joined = watcher.finish("joining read signal watcher").await;
    reader.close().await;
    joined?;
    result
}

async fn execute(
    reader: &Reader,
    spec: QuerySpec,
    command: ReadCommand,
    cancel: &CancellationToken,
) -> Result<ExitCode> {
    match command {
        ReadCommand::Freshness {
            limit,
            include_pending,
            ..
        } => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
            let freshness = request::freshness_request(now, limit, include_pending)?;
            if freshness.include_pending {
                write_report(
                    &reader
                        .scope_coverage(freshness.now_ms, freshness.limit, cancel)
                        .await?,
                )?;
            } else {
                write_report(
                    &reader
                        .scope_freshness(freshness.now_ms, freshness.limit, cancel)
                        .await?,
                )?;
            }
        }
        ReadCommand::Get(options) => {
            let query = reader.prepare(spec)?;
            let get = request::get_request(
                options.account,
                options.region,
                options.kind,
                options.id,
                options.max_record_bytes,
            );
            let detail = reader
                .detail(&query, &get.key, get.max_record_bytes, cancel)
                .await?
                .context("resource not found in stored inventory")?;
            write_report(&detail)?;
        }
        ReadCommand::Page(options) => {
            let query = reader.prepare(spec)?;
            let page_req = request::page_request(
                options.after.as_deref(),
                options.page_rows,
                options.page_bytes,
            )?;
            let page = reader
                .live_page(&query, page_req.after.as_ref(), page_req.budget, cancel)
                .await?;
            write_report(&page)?;
        }
        ReadCommand::Export(options) => {
            let query = reader.prepare(spec)?;
            let export_options = request::export_options(request::ExportInput {
                mode: options.mode,
                projection: options.projection,
                page_rows: options.page_rows,
                page_bytes: options.page_bytes,
                max_rows: options.max_rows,
                max_bytes: options.max_bytes,
                max_record_bytes: options.max_record_bytes,
                resume: options.resume,
            });
            let summary = reader
                .export(&query, &options.output, export_options, cancel)
                .await?;
            write_report(&summary)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn load_query(options: &ReadSourceArgs) -> Result<QuerySpec> {
    match query::resolve_query_source(options)? {
        query::QuerySource::File(path) => {
            let mut bytes = Vec::new();
            crate::catalog::open_query_file(path)?
                .take(query::QUERY_FILE_READ_LIMIT)
                .read_to_end(&mut bytes)?;
            query::parse_query_file_bytes(&bytes)
        }
        query::QuerySource::Inline(spec) => Ok(spec),
    }
}
