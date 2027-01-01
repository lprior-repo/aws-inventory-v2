use std::path::Path;

use crate::native::{NativeReadError, NativeSnapshot};
use futures_util::{TryStreamExt, stream};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::{
    ExportMode, ExportOptions, ExportProjection, ExportSummary,
    checkpoint::Checkpoint,
    files::{Paths, require_absent},
    writer::Writer,
};
use crate::{
    Cursor, Query, ReadError, Reader, ResourceHeader, cursor,
    error::{cancel_read, check_cancel},
    reader::native_page,
};

pub(super) async fn export(
    reader: &Reader,
    query: &Query,
    output: &Path,
    options: ExportOptions,
    cancel: &CancellationToken,
) -> Result<ExportSummary, ReadError> {
    export_with_hooks(
        ExportSource {
            reader,
            query,
            cancel,
        },
        &options,
        output,
        || {},
        || {},
    )
    .await
}

#[cfg(test)]
pub(super) async fn export_with_page_hook(
    reader: &Reader,
    query: &Query,
    output: &Path,
    options: ExportOptions,
    cancel: &CancellationToken,
    after_page: impl FnMut(),
) -> Result<ExportSummary, ReadError> {
    export_with_hooks(
        ExportSource {
            reader,
            query,
            cancel,
        },
        &options,
        output,
        after_page,
        || {},
    )
    .await
}

#[cfg(test)]
pub(super) async fn export_with_detail_hook(
    reader: &Reader,
    query: &Query,
    output: &Path,
    options: ExportOptions,
    cancel: &CancellationToken,
    after_detail_chunk: impl FnMut(),
) -> Result<ExportSummary, ReadError> {
    export_with_hooks(
        ExportSource {
            reader,
            query,
            cancel,
        },
        &options,
        output,
        || {},
        after_detail_chunk,
    )
    .await
}

async fn export_with_hooks(
    source: ExportSource<'_>,
    options: &ExportOptions,
    output: &Path,
    mut after_page: impl FnMut(),
    mut after_detail_chunk: impl FnMut(),
) -> Result<ExportSummary, ReadError> {
    let reader = source.reader;
    let cancel = source.cancel;
    check_cancel(cancel)?;
    let mut paths = Paths::new(output).await?;
    let lock = paths.lock_unpublished().await?;
    let native = cancel_read(cancel, reader.native.snapshot()).await?;
    let contract = cursor::contract(native.contract());
    let catalog_digest = base16ct::lower::encode_string(&native.contract().catalog_digest);
    let first = if options.mode == ExportMode::Live {
        cancel_read(cancel, native.finish()).await?;
        None
    } else {
        Some(native)
    };
    let state = start(&mut paths, &source, &contract, &catalog_digest, options).await?;
    let result = collect(
        source,
        first,
        state,
        &paths,
        *options,
        &mut after_page,
        &mut after_detail_chunk,
    )
    .await
    .and_then(|summary| {
        check_cancel(cancel)?;
        Ok(summary)
    });
    match result {
        Ok(summary) => {
            paths.publish(lock).await?;
            Ok(summary)
        }
        Err(error) if options.mode == ExportMode::Snapshot => {
            Err(discard_on_error(&mut paths, error).await)
        }
        Err(error) => Err(error),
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
    paths: &mut Paths,
    source: &ExportSource<'_>,
    contract: &str,
    catalog_digest: &str,
    options: &ExportOptions,
) -> Result<State, ReadError> {
    let query = source.query;
    let cancel = source.cancel;
    if options.resume {
        let checkpoint = Checkpoint::read(paths).await?;
        let next = checkpoint.validate(paths, query, contract, options.projection)?;
        if checkpoint.catalog_digest != catalog_digest {
            return Err(ReadError::Checkpoint);
        }
        let writer = Writer::resume(paths, &checkpoint, *options, cancel).await?;
        return Ok(State {
            writer,
            contract: contract.to_owned(),
            catalog_digest: catalog_digest.to_owned(),
            next,
            complete: checkpoint.complete,
        });
    }
    require_absent(&paths.checkpoint).await?;
    let writer = Writer::create(paths, *options).await?;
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
        let cause = if options.mode == ExportMode::Live {
            match super::files::remove_if_present(&paths.checkpoint).await {
                Ok(()) => error,
                Err(cleanup) => ReadError::Cleanup {
                    cause: Box::new(error),
                    cleanup,
                },
            }
        } else {
            error
        };
        return Err(discard_on_error(paths, cause).await);
    }
    Ok(state)
}

async fn discard_on_error(paths: &mut Paths, cause: ReadError) -> ReadError {
    match paths.discard_partial().await {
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
    options: &ExportOptions,
    cancel: &CancellationToken,
) -> Result<(), ReadError> {
    let header = ArtifactHeader {
        artifact: "aws-inventory.native-export",
        version: 2,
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
    state.writer.item(&header, false, cancel).await?;
    if options.mode == ExportMode::Live {
        checkpoint(state, paths, query, *options).await?;
    }
    Ok(())
}

struct ExportSource<'a> {
    reader: &'a Reader,
    query: &'a Query,
    cancel: &'a CancellationToken,
}

async fn collect(
    source: ExportSource<'_>,
    first: Option<NativeSnapshot>,
    mut state: State,
    paths: &Paths,
    options: ExportOptions,
    after_page: &mut impl FnMut(),
    after_detail_chunk: &mut impl FnMut(),
) -> Result<ExportSummary, ReadError> {
    let ExportSource {
        reader,
        query,
        cancel,
    } = source;
    let nonce = (options.mode == ExportMode::Snapshot).then(|| uuid::Uuid::new_v4().to_string());
    let mut snapshot = first;
    while !state.complete {
        check_cancel(cancel)?;
        let mut native = match snapshot.take() {
            Some(present_snapshot) => present_snapshot,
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
            after_detail_chunk,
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
        after_page();
    }
    if let Some(present_snapshot) = snapshot {
        cancel_read(cancel, present_snapshot.finish()).await?;
    }
    state.writer.synchronize().await?;
    check_cancel(cancel)?;
    Ok(ExportSummary::from_observed(
        options,
        state.writer.rows,
        state.writer.bytes,
        state.writer.sha256(),
        state.contract,
        state.catalog_digest,
    ))
}

async fn checkpoint(
    state: &mut State,
    paths: &Paths,
    query: &Query,
    options: ExportOptions,
) -> Result<(), ReadError> {
    state.writer.synchronize().await?;
    Checkpoint {
        version: 2,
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
    after_detail_chunk: &mut impl FnMut(),
) -> Result<(), ReadError> {
    if options.projection == ExportProjection::Headers {
        stream::iter(rows.into_iter().map(Ok))
            .try_fold(writer, |item_writer, row| async move {
                item_writer.item(&row, true, cancel).await?;
                Ok::<_, ReadError>(item_writer)
            })
            .await?;
        return Ok(());
    }
    let (keys, hashes): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|row| (row.key, row.content_hash))
        .unzip();
    let page_bytes = options.max_record_bytes.saturating_mul(2).min(67_108_864);
    let mut pending = Vec::with_capacity(keys.len());
    if !keys.is_empty() {
        pending.push((0, keys.len()));
    }
    while let Some((start, end)) = pending.pop() {
        check_cancel(cancel)?;
        let chunk_len = end
            .checked_sub(start)
            .ok_or(ReadError::InconsistentDetail)?;
        let key_chunk = keys.get(start..end).ok_or(ReadError::InconsistentDetail)?;
        let hash_chunk = hashes
            .get(start..end)
            .ok_or(ReadError::InconsistentDetail)?;
        let details = match cancel_read(
            cancel,
            snapshot.details(
                &query.filter,
                key_chunk,
                options.max_record_bytes,
                page_bytes,
            ),
        )
        .await
        {
            Ok(details) => details,
            Err(ReadError::Native(NativeReadError::ResourceBudget)) if chunk_len > 1 => {
                let midpoint = start
                    .checked_add(chunk_len / 2)
                    .ok_or(ReadError::InconsistentDetail)?;
                pending.push((midpoint, end));
                pending.push((start, midpoint));
                continue;
            }
            Err(error) => return Err(error),
        };
        if details.len() != chunk_len {
            return Err(ReadError::InconsistentDetail);
        }
        for ((key, hash), detail) in key_chunk.iter().zip(hash_chunk).zip(details) {
            if key != &detail.key || hash != &detail.content_hash {
                return Err(ReadError::InconsistentDetail);
            }
            writer.item(&detail, true, cancel).await?;
        }
        after_detail_chunk();
        check_cancel(cancel)?;
    }
    Ok(())
}
