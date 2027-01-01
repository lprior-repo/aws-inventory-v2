use super::{
    Observation, RunContext, SuiteResult, elapsed,
    fixture::Fixture,
    read,
    types::{Filter, OverlapCase, Phase, Strategy, SweepLayout, WriteCase},
    write,
};
use futures_util::{StreamExt, stream};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::{Reader, ReaderOptions, Snapshot};
use std::{collections::BTreeMap, time::Instant};
use tokio_util::sync::CancellationToken;

pub(super) async fn run(
    case: &OverlapCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    write::seed(case.shape, catalog, fixture, context).await?;
    let reader = Reader::open(
        &fixture.url,
        ReaderOptions {
            max_connections: u32::from(case.readers),
            ..ReaderOptions::default()
        },
    )
    .await?;
    let result = run_owned(case, catalog, fixture, context, &reader).await;
    reader.close().await;
    result
}

async fn run_owned(
    case: &OverlapCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
    reader: &Reader,
) -> SuiteResult<Observation> {
    let revision = crate::pipeline_oracle::revision(&fixture.url).await?;
    let writer_case = WriteCase {
        shape: case.shape,
        phase: Phase::TagUpdate,
        copy_min_rows: 256,
        strategy: Strategy::Direct {
            concurrency: case.writer_concurrency,
            pool: 8,
        },
        pool: 8,
        layout: SweepLayout::PerScope,
        tagged: true,
    };
    let sweeps = write::seed_works(case.shape, Phase::TagUpdate, &fixture.store).await?;
    let snapshots = snapshots(case.readers, reader).await?;
    let started = Instant::now();
    let (written, read) = tokio::join!(
        measured_write(&writer_case, catalog, fixture, &sweeps, started),
        measured_reads(case, snapshots, started)
    );
    let elapsed_ns = elapsed(started)?;
    let (resolved_written, write_start, write_end) = written?;
    let (resolved_read, read_start, read_end) = read?;
    for sample in &resolved_read {
        if sample.rows.len() != case.shape.resources()? || !sample.complete {
            return Err("snapshot reader lost or duplicated rows while writer changed tags".into());
        }
        read::verify_all(&sample.rows, case.shape, Filter::Tag)?;
    }
    crate::pipeline_oracle::check(
        &fixture.workload(case.shape, context)?,
        &fixture.store,
        &sweeps,
        crate::pipeline::Phase::TagUpdate,
        revision,
    )
    .await?;
    visible_after(case, reader).await?;
    let resources = u64::try_from(case.shape.resources()?)?;
    let operations = resources
        .checked_mul(u64::from(case.readers))
        .ok_or("overlap read count overflow")?;
    Ok(Observation {
        elapsed_ns,
        operations,
        bytes: 0,
        checks: operations.saturating_add(resources).saturating_add(1),
        latencies_ns: resolved_read
            .into_iter()
            .flat_map(|sample| sample.latencies)
            .collect(),
        counters: BTreeMap::from([
            ("reader_rows".into(), operations),
            ("writer_pages".into(), resolved_written.operations),
            ("writer_elapsed_ns".into(), resolved_written.elapsed_ns),
            (
                "reader_window_ns".into(),
                read_end.saturating_sub(read_start),
            ),
            (
                "overlap_window_ns".into(),
                write_end
                    .min(read_end)
                    .saturating_sub(write_start.max(read_start)),
            ),
            ("reader_pool_connections".into(), u64::from(case.readers)),
            (
                "writer_pool_connections".into(),
                u64::from(fixture.store.config().max_connections()),
            ),
        ]),
    })
}

async fn snapshots(count: u8, reader: &Reader) -> SuiteResult<Vec<Snapshot>> {
    let query = reader.prepare(read::query(Filter::Tag))?;
    let cancel = CancellationToken::new();
    let results = stream::iter(0..count)
        .then(|_| reader.snapshot(&query, &cancel))
        .collect::<Vec<_>>()
        .await;
    let mut valid = Vec::with_capacity(usize::from(count));
    let mut failure = None;
    for result in results {
        match result {
            Ok(snapshot) => valid.push(snapshot),
            Err(error) => {
                failure = Some(error);
            }
        }
    }
    if let Some(error) = failure {
        let cleanup = stream::iter(valid)
            .then(|snapshot| snapshot.finish(&cancel))
            .collect::<Vec<_>>()
            .await;
        for result in cleanup {
            result?;
        }
        return Err(error.into());
    }
    Ok(valid)
}

async fn measured_write(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    sweeps: &[inventory_engine::inventory::SweepId],
    origin: Instant,
) -> SuiteResult<(Observation, u64, u64)> {
    let started = elapsed(origin)?;
    let result = write::prepared(case, catalog, fixture, sweeps).await?;
    Ok((result, started, elapsed(origin)?))
}

async fn measured_reads(
    case: &OverlapCase,
    snapshots: Vec<Snapshot>,
    origin: Instant,
) -> SuiteResult<(Vec<read::Collected>, u64, u64)> {
    let started = elapsed(origin)?;
    let results = stream::iter(snapshots)
        .map(|snapshot| scan(case, snapshot))
        .buffer_unordered(usize::from(case.readers))
        .collect::<Vec<_>>()
        .await;
    let ended = elapsed(origin)?;
    Ok((
        results.into_iter().collect::<SuiteResult<Vec<_>>>()?,
        started,
        ended,
    ))
}

async fn scan(case: &OverlapCase, mut snapshot: Snapshot) -> SuiteResult<read::Collected> {
    let cancel = CancellationToken::new();
    let calls = case
        .shape
        .resources()?
        .div_ceil(usize::from(case.page_rows));
    let result = read::collect(
        &mut snapshot,
        None,
        calls,
        read::budget(case.page_rows),
        &cancel,
    )
    .await;
    let cleanup = snapshot.finish(&cancel).await;
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error.into()),
        (Err(error), Err(failed_cleanup)) => {
            Err(format!("{error}; snapshot cleanup failed: {failed_cleanup}").into())
        }
    }
}

async fn visible_after(case: &OverlapCase, reader: &Reader) -> SuiteResult {
    let query = reader.prepare(read::query(Filter::Tag))?;
    let snapshot = reader.snapshot(&query, &CancellationToken::new()).await?;
    let sample = scan(case, snapshot).await?;
    let per_scope = case.shape.per_scope()?;
    let expected = per_scope
        .checked_sub(per_scope.div_ceil(4))
        .and_then(|rows| rows.checked_mul(usize::from(case.shape.scopes)))
        .ok_or("post-write tag count overflow")?;
    if sample.rows.len() != expected || !sample.complete {
        return Err("new reader snapshot did not observe committed tag removals".into());
    }
    read::verify_after_tag_update(&sample.rows, case.shape)
}
