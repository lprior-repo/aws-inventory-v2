use anyhow::{Context, Result, ensure};
use inventory_read::{
    Cursor, ExportMode, ExportOptions, ExportProjection, PageBudget, QuerySpec, Reader,
    ReaderOptions, TagSpec,
};
use std::{io::Read, process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

use crate::cli::{ReadCommand, ReadMode, ReadProjection, ReadSourceArgs};
use crate::command_output::write_report;

pub(super) async fn run(command: ReadCommand) -> Result<ExitCode> {
    let (source, spec) = match &command {
        ReadCommand::Freshness { connection, .. } => (connection, QuerySpec::default()),
        ReadCommand::Get(value) => (&value.connection, QuerySpec::default()),
        ReadCommand::Page(value) => (&value.source.connection, query(&value.source)?),
        ReadCommand::Export(value) => (&value.source.connection, query(&value.source)?),
    };
    let url = std::env::var(&source.database_env)
        .with_context(|| format!("set {} to a PostgreSQL reader URL", source.database_env))?;
    let reader = Reader::open(
        &url,
        ReaderOptions {
            max_connections: source.connections,
            acquire_timeout: Duration::from_millis(source.acquire_timeout_ms),
            statement_timeout: Duration::from_millis(source.statement_timeout_ms),
            max_snapshot_age: Duration::from_millis(source.snapshot_max_age_ms),
        },
    )
    .await?;
    let cancel = CancellationToken::new();
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        &cancel,
        crate::signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "read signal watcher failed"),
    );
    let result = execute(&reader, spec, command, &cancel).await;
    let joined = watcher.finish("joining read signal watcher").await;
    reader.close().await;
    crate::command_output::settle(result, joined)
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
            let now_ms = i64::try_from(now.as_millis())?;
            let limit = usize::from(limit);
            if include_pending {
                write_report(&reader.scope_coverage(now_ms, limit, cancel).await?)?;
            } else {
                write_report(&reader.scope_freshness(now_ms, limit, cancel).await?)?;
            }
        }
        ReadCommand::Get(options) => {
            let query = reader.prepare(spec)?;
            let key = inventory_core::inventory::ResourceKey {
                account: options.account,
                region: options.region,
                kind: options.kind,
                id: options.id,
            };
            let detail = reader
                .detail(&query, &key, options.max_record_bytes, cancel)
                .await?
                .context("resource not found in stored inventory")?;
            write_report(&detail)?;
        }
        ReadCommand::Page(options) => {
            let query = reader.prepare(spec)?;
            let cursor = options.after.as_deref().map(Cursor::parse).transpose()?;
            let page = reader
                .live_page(
                    &query,
                    cursor.as_ref(),
                    PageBudget {
                        max_rows: options.page_rows,
                        max_bytes: options.page_bytes,
                    },
                    cancel,
                )
                .await?;
            write_report(&page)?;
        }
        ReadCommand::Export(options) => {
            let query = reader.prepare(spec)?;
            let summary = reader
                .export(
                    &query,
                    &options.output,
                    ExportOptions {
                        mode: match options.mode {
                            ReadMode::Snapshot => ExportMode::Snapshot,
                            ReadMode::Live => ExportMode::Live,
                        },
                        projection: match options.projection {
                            ReadProjection::Headers => ExportProjection::Headers,
                            ReadProjection::Records => ExportProjection::Records,
                        },
                        page: PageBudget {
                            max_rows: options.page_rows,
                            max_bytes: options.page_bytes,
                        },
                        max_rows: options.max_rows,
                        max_bytes: options.max_bytes,
                        max_record_bytes: options.max_record_bytes,
                        resume: options.resume,
                    },
                    cancel,
                )
                .await?;
            write_report(&summary)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn query(options: &ReadSourceArgs) -> Result<QuerySpec> {
    if let Some(path) = &options.query_file {
        ensure!(
            options.account.is_none()
                && options.region.is_none()
                && options.kind.is_none()
                && options.text.is_none()
                && options.tag_key.is_none()
                && options.tag_value.is_none()
                && options.changed_since_ms.is_none()
                && options.changed_before_ms.is_none(),
            "query-file is mutually exclusive with inline filter flags"
        );
        let mut bytes = Vec::new();
        crate::catalog::open_regular(path)?
            .take(65_537)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 65_536, "query file exceeds 64 KiB");
        return Ok(toml::from_str(std::str::from_utf8(&bytes)?)?);
    }
    Ok(QuerySpec {
        account: options.account.clone(),
        region: options.region.clone(),
        kind: options.kind.clone(),
        text: options.text.clone(),
        tag: options.tag_key.as_ref().map(|key| TagSpec {
            key: key.clone(),
            value: options.tag_value.clone(),
        }),
        changed_since_ms: options.changed_since_ms,
        changed_before_ms: options.changed_before_ms,
    })
}
