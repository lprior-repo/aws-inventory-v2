use anyhow::{Context, Result, ensure};
use inventory_read::{
    Cursor, ExportMode, ExportOptions, ExportProjection, PageBudget, QuerySpec, Reader,
    ReaderOptions, TagSpec,
};
use std::{
    io::{Read, Write},
    process::ExitCode,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

use crate::cli::{ReadCommand, ReadMode, ReadProjection, ReadSourceArgs};

pub(super) async fn run(command: ReadCommand) -> Result<ExitCode> {
    let source = match &command {
        ReadCommand::Page(value) => &value.source,
        ReadCommand::Export(value) => &value.source,
    };
    let spec = query(source)?;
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
    let result = with_signal(&reader, spec, command).await;
    reader.close().await;
    result
}

async fn with_signal(reader: &Reader, spec: QuerySpec, command: ReadCommand) -> Result<ExitCode> {
    let cancel = CancellationToken::new();
    let done = CancellationToken::new();
    let mut tasks = tokio::task::JoinSet::new();
    let signal_cancel = cancel.clone();
    let signal_done = done.clone();
    tasks.spawn(async move {
        tokio::select! {biased;()=signal_done.cancelled()=>{},result=shutdown_signal()=>{if let Err(error)=result{tracing::warn!(%error,"read signal watcher failed");}signal_cancel.cancel();}}
    });
    let result = execute(reader, spec, command, &cancel).await;
    done.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined.context("joining read signal watcher")?;
    }
    result
}

async fn execute(
    reader: &Reader,
    spec: QuerySpec,
    command: ReadCommand,
    cancel: &CancellationToken,
) -> Result<ExitCode> {
    let query = reader.prepare(spec)?;
    match command {
        ReadCommand::Page(options) => {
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
            write_json(&page)?;
        }
        ReadCommand::Export(options) => {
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
            write_json(&summary)?;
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
        std::fs::File::open(path)?
            .take(65_537)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 65_536, "query file exceeds 64 KiB");
        return Ok(serde_json::from_slice(&bytes)?);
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

fn write_json(value: &impl serde::Serialize) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    serde_json::to_writer(&mut stdout, value)?;
    stdout.write_all(b"\n")?;
    Ok(())
}

async fn shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {result=tokio::signal::ctrl_c()=>result,_=terminate.recv()=>Ok(())}
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await
    }
}
