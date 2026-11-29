use std::path::Path;

use cmdb_view::NativeSnapshot;
use futures_util::{TryStreamExt, stream};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::{
    ExportMode, ExportOptions, ExportProjection, ExportSummary, checkpoint::Checkpoint,
    files::Paths, writer::Writer,
};
use crate::{
    Cursor, Query, ReadError, Reader, ResourceHeader, StoredResource, cursor,
    error::{cancel_read, check_cancel},
    reader::native_page,
    wire,
};

pub(super) async fn export(
    reader: &Reader,
    query: &Query,
    output: &Path,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<ExportSummary, ReadError> {
    check_cancel(cancel)?;
    let paths = Paths::new(output).await?;
    let _lock = paths.lock().await?;
    paths.reject_published().await?;
    let native = cancel_read(cancel, reader.native.snapshot()).await?;
    let contract = cursor::contract(native.contract());
    let catalog_digest = base16ct::lower::encode_string(&native.contract().catalog_digest);
    let first = if options.mode == ExportMode::Live {
        cancel_read(cancel, native.finish()).await?;
        None
    } else {
        Some(native)
    };
    let state = start(&paths, query, &contract, &catalog_digest, options, cancel).await?;
    let result = collect(reader, first, state, query, &paths, options, cancel)
        .await
        .and_then(|summary| {
            check_cancel(cancel)?;
            Ok(summary)
        });
    match result {
        Ok(summary) => match paths.publish().await {
            Ok(()) => Ok(summary),
            Err(error @ ReadError::Published(_)) => Err(error),
            Err(error) => Err(discard_on_error(&paths, options.mode, error).await),
        },
        Err(error) => Err(discard_on_error(&paths, options.mode, error).await),
    }
}

struct State {
    writer: Writer,
    contract: String,
    catalog_digest: String,
    next: Option<Cursor>,
    complete: bool,
}

async fn start(
    paths: &Paths,
    query: &Query,
    contract: &str,
    catalog_digest: &str,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<State, ReadError> {
    if options.resume {
        let checkpoint = Checkpoint::read(paths).await?;
        let next = checkpoint.validate(paths, query, contract, options.projection)?;
        if checkpoint.catalog_digest != catalog_digest {
            return Err(ReadError::Checkpoint);
        }
        let writer = Writer::resume(paths, &checkpoint, options, cancel).await?;
        return Ok(State {
            writer,
            contract: contract.to_owned(),
            catalog_digest: catalog_digest.to_owned(),
            next,
            complete: checkpoint.complete,
        });
    }
    paths.reject_checkpoint().await?;
    let writer = Writer::create(paths, options).await?;
    let mut state = State {
        writer,
        contract: contract.to_owned(),
        catalog_digest: catalog_digest.to_owned(),
        next: None,
        complete: false,
    };
    let result = initial_header(&mut state, paths, query, options, cancel).await;
    if let Err(error) = result {
        drop(state);
        if options.mode == ExportMode::Live
            && let Err(cleanup) = super::files::remove_if_present(&paths.checkpoint).await
        {
            return Err(ReadError::Cleanup {
                cause: Box::new(error),
                cleanup,
            });
        }
        return Err(discard_on_error(paths, ExportMode::Snapshot, error).await);
    }
    Ok(state)
}

async fn discard_on_error(paths: &Paths, mode: ExportMode, cause: ReadError) -> ReadError {
    if mode != ExportMode::Snapshot {
        return cause;
    }
    match paths.discard_snapshot().await {
        Ok(()) => cause,
        Err(cleanup) => ReadError::Cleanup {
            cause: Box::new(cause),
            cleanup,
        },
    }
}

#[derive(Serialize)]
struct ArtifactHeader<'a> {
    artifact: &'static str,
    version: u8,
    mode: ExportMode,
    projection: ExportProjection,
    consistency: &'static str,
    contract: &'a str,
    catalog_digest: &'a str,
    query: &'a crate::QuerySpec,
    record_format: &'static str,
}

async fn initial_header(
    state: &mut State,
    paths: &Paths,
    query: &Query,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<(), ReadError> {
    let header = ArtifactHeader {
        artifact: "aws-inventory.native-export",
        version: 1,
        mode: options.mode,
        projection: options.projection,
        consistency: match options.mode {
            ExportMode::Snapshot => {
                "one repeatable-read transaction; session-bound until publication"
            }
            ExportMode::Live => {
                "keyset traversal of changing current state; pages may observe different commits"
            }
        },
        contract: &state.contract,
        catalog_digest: &state.catalog_digest,
        query: query.spec(),
        record_format: "inventory-cbor-v1-hex; requires matching reviewed catalog",
    };
    state.writer.line(&header, false, cancel).await?;
    if options.mode == ExportMode::Live {
        checkpoint(state, paths, query, options).await?;
    }
    Ok(())
}

async fn collect(
    reader: &Reader,
    first: Option<NativeSnapshot>,
    mut state: State,
    query: &Query,
    paths: &Paths,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<ExportSummary, ReadError> {
    let nonce = (options.mode == ExportMode::Snapshot).then(|| uuid::Uuid::new_v4().to_string());
    let mut snapshot = first;
    while !state.complete {
        check_cancel(cancel)?;
        let mut native = match snapshot.take() {
            Some(snapshot) => snapshot,
            None => cancel_read(cancel, reader.native.snapshot()).await?,
        };
        if cursor::contract(native.contract()) != state.contract {
            return Err(ReadError::CursorContract);
        }
        let page = native_page(
            &mut native,
            query,
            state.next.as_ref(),
            options.page,
            nonce.as_deref(),
            cancel,
        )
        .await?;
        write_rows(
            &mut state.writer,
            &mut native,
            query,
            page.rows,
            options,
            cancel,
        )
        .await?;
        state.complete = page.next.is_none();
        state.next = page.next;
        if options.mode == ExportMode::Live {
            cancel_read(cancel, native.finish()).await?;
            checkpoint(&mut state, paths, query, options).await?;
        } else {
            snapshot = Some(native);
        }
    }
    if let Some(snapshot) = snapshot {
        cancel_read(cancel, snapshot.finish()).await?;
    }
    state.writer.synchronize().await?;
    check_cancel(cancel)?;
    Ok(ExportSummary {
        rows: state.writer.rows,
        bytes: state.writer.bytes,
        sha256: state.writer.sha256(),
        mode: options.mode,
        projection: options.projection,
        resumed: options.resume,
        contract: state.contract,
        catalog_digest: state.catalog_digest,
    })
}

async fn checkpoint(
    state: &mut State,
    paths: &Paths,
    query: &Query,
    options: ExportOptions,
) -> Result<(), ReadError> {
    state.writer.synchronize().await?;
    Checkpoint {
        version: 1,
        output: paths.identity.clone(),
        query: query.fingerprint().to_owned(),
        contract: state.contract.clone(),
        catalog_digest: state.catalog_digest.clone(),
        projection: options.projection,
        bytes: state.writer.bytes,
        rows: state.writer.rows,
        sha256: state.writer.sha256(),
        next: state.next.as_ref().map(|value| value.as_str().to_owned()),
        complete: state.complete,
    }
    .persist(paths)
    .await
}

async fn write_rows(
    writer: &mut Writer,
    snapshot: &mut NativeSnapshot,
    query: &Query,
    rows: Vec<ResourceHeader>,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<(), ReadError> {
    if options.projection == ExportProjection::Headers {
        stream::iter(rows.into_iter().map(Ok))
            .try_fold(writer, |writer, row| async move {
                writer.line(&row, true, cancel).await?;
                Ok::<_, ReadError>(writer)
            })
            .await?;
        return Ok(());
    }
    let keys: Vec<_> = rows.iter().map(|row| row.key.clone()).collect();
    let page_bytes = options.max_record_bytes.saturating_mul(2).min(67_108_864);
    let details = cancel_read(
        cancel,
        snapshot.details(&query.filter, &keys, options.max_record_bytes, page_bytes),
    )
    .await?;
    if details.len() != rows.len() {
        return Err(ReadError::InconsistentDetail);
    }
    stream::iter(rows.into_iter().zip(details).map(Ok))
        .try_fold(writer, |writer, (row, detail)| async move {
            if row.key != detail.key || row.content_hash != detail.content_hash {
                return Err(ReadError::InconsistentDetail);
            }
            writer
                .line(&detail_line(&row, &detail), true, cancel)
                .await?;
            Ok::<_, ReadError>(writer)
        })
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct DetailLine<'a> {
    #[serde(flatten)]
    header: wire::Header<'a>,
    record_cbor_hex: String,
    tags: Vec<(&'a str, &'a str)>,
    tags_truncated: bool,
    tag_observation: Option<TagObservation>,
}

#[derive(Serialize)]
struct TagObservation {
    coverage: &'static str,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
}

fn detail_line<'a>(header: &'a ResourceHeader, detail: &'a StoredResource) -> DetailLine<'a> {
    DetailLine {
        header: wire::header(header),
        record_cbor_hex: base16ct::lower::encode_string(detail.record.as_bytes()),
        tags: detail
            .tags
            .iter()
            .map(|tag| (tag.key.as_str(), tag.value.as_str()))
            .collect(),
        tags_truncated: detail.tags_truncated,
        tag_observation: detail.tag_observation.map(|value| TagObservation {
            coverage: value.coverage.as_str(),
            observed_at_ms: value.observed_at_ms,
            last_complete_at_ms: value.last_complete_at_ms,
        }),
    }
}
