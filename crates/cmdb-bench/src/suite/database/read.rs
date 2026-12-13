mod oracle;

use super::{Observation, RunContext, SuiteResult, elapsed, fixture::Fixture, types::*, write};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::{
    Cursor, ExportMode, ExportOptions, ExportProjection, PageBudget, QuerySpec, Reader,
    ReaderOptions, ResourceHeader, Snapshot, TagSpec,
};
use std::{collections::BTreeMap, time::Instant};
use tokio_util::sync::CancellationToken;

pub(super) async fn run(
    case: &ReadCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    write::seed(case.shape, catalog, fixture, context).await?;
    fixture.state(case.state).await?;
    let reader = Reader::open(&fixture.url, ReaderOptions::default()).await?;
    let result = measure(case, &reader).await;
    reader.close().await;
    result
}

async fn measure(case: &ReadCase, reader: &Reader) -> SuiteResult<Observation> {
    let query = reader.prepare(query(case.filter))?;
    let cancel = CancellationToken::new();
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    let sampled = pages(case, &mut snapshot, &cancel).await;
    let finished = snapshot.finish(&cancel).await;
    let sample = match (sampled, finished) {
        (Ok(sample), Ok(())) => sample,
        (Err(error), Ok(())) => return Err(error),
        (Ok(_), Err(error)) => return Err(error.into()),
        (Err(error), Err(cleanup)) => {
            return Err(format!("{error}; snapshot finish failed: {cleanup}").into());
        }
    };
    let elapsed_ns = elapsed(sample.started)?;
    oracle::headers(&sample.rows, case.shape, case.filter, sample.offset)?;
    let actual = sample.rows.len();
    let expected = if case.access == Access::All {
        case.filter.expected(case.shape)?
    } else {
        case.filter
            .expected(case.shape)?
            .saturating_sub(sample.offset)
            .min(usize::from(case.page_rows))
    };
    if actual != expected {
        return Err("keyset read returned wrong result count".into());
    }
    Ok(Observation {
        elapsed_ns,
        operations: u64::try_from(actual)?,
        bytes: 0,
        checks: u64::try_from(actual)?.saturating_add(1),
        latencies_ns: sample.latencies,
        counters: BTreeMap::from([
            ("returned_rows".into(), u64::try_from(actual)?),
            (
                "preceding_rows_excluded".into(),
                u64::try_from(sample.offset)?,
            ),
            ("retained_header_bytes".into(), sample.retained_bytes),
            (
                "fixture_resources".into(),
                u64::try_from(case.shape.resources()?)?,
            ),
        ]),
    })
}

struct Sample {
    started: Instant,
    rows: Vec<ResourceHeader>,
    latencies: Vec<u64>,
    offset: usize,
    retained_bytes: u64,
}

async fn pages(
    case: &ReadCase,
    snapshot: &mut Snapshot,
    cancel: &CancellationToken,
) -> SuiteResult<Sample> {
    let expected = case.filter.expected(case.shape)?;
    let page_rows = usize::from(case.page_rows);
    let skipped = if case.access == Access::Deep {
        expected
            .saturating_sub(1)
            .checked_div(page_rows)
            .ok_or("zero deep-read page size")?
    } else {
        0
    };
    let after = prime(snapshot, skipped, budget(case.page_rows), cancel).await?;
    let offset = skipped
        .checked_mul(page_rows)
        .ok_or("deep read offset overflow")?;
    let started = Instant::now();
    let calls = if case.access == Access::All {
        expected.div_ceil(page_rows).max(1)
    } else {
        1
    };
    let collected = collect(snapshot, after, calls, budget(case.page_rows), cancel).await?;
    if case.access == Access::All && !collected.complete {
        return Err("keyset traversal did not terminate within fixture bound".into());
    }
    Ok(Sample {
        started,
        rows: collected.rows,
        latencies: collected.latencies,
        offset,
        retained_bytes: collected.retained_bytes,
    })
}

async fn prime(
    snapshot: &mut Snapshot,
    count: usize,
    budget: PageBudget,
    cancel: &CancellationToken,
) -> SuiteResult<Option<Cursor>> {
    let (_, after) = stream::iter(0..count)
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .try_fold((snapshot, None), |(snapshot, after), _| async move {
            let page = snapshot.page(after.as_ref(), budget, cancel).await?;
            let next = page
                .next
                .ok_or("deep-cursor priming exhausted the result set")?;
            Ok((snapshot, Some(next)))
        })
        .await?;
    Ok(after)
}

pub(super) struct Collected {
    after: Option<Cursor>,
    pub(super) rows: Vec<ResourceHeader>,
    pub(super) latencies: Vec<u64>,
    retained_bytes: u64,
    pub(super) complete: bool,
}

pub(super) async fn collect(
    snapshot: &mut Snapshot,
    after: Option<Cursor>,
    calls: usize,
    budget: PageBudget,
    cancel: &CancellationToken,
) -> SuiteResult<Collected> {
    let initial = Collected {
        after,
        rows: Vec::new(),
        latencies: Vec::new(),
        retained_bytes: 0,
        complete: false,
    };
    let (_, collected) = stream::iter(0..calls)
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .try_fold(
            (snapshot, initial),
            |(snapshot, mut collected), _| async move {
                if collected.complete {
                    return Ok((snapshot, collected));
                }
                let started = Instant::now();
                let page = snapshot
                    .page(collected.after.as_ref(), budget, cancel)
                    .await?;
                collected.latencies.push(elapsed(started)?);
                collected.retained_bytes = collected
                    .retained_bytes
                    .checked_add(u64::try_from(page.retained_bytes)?)
                    .ok_or("header byte counter overflow")?;
                collected.complete = page.next.is_none();
                collected.after = page.next;
                collected.rows.try_reserve(page.rows.len())?;
                collected.rows.extend(page.rows);
                Ok((snapshot, collected))
            },
        )
        .await?;
    Ok(collected)
}

pub(super) fn budget(rows: u16) -> PageBudget {
    PageBudget {
        max_rows: rows,
        max_bytes: 16_777_216,
    }
}

pub(super) fn query(filter: Filter) -> QuerySpec {
    match filter {
        Filter::All => QuerySpec::default(),
        Filter::Account => QuerySpec {
            account: Some("000000000001".into()),
            ..QuerySpec::default()
        },
        Filter::Tag => QuerySpec {
            tag: Some(TagSpec {
                key: "owner".into(),
                value: Some("inventory".into()),
            }),
            ..QuerySpec::default()
        },
        Filter::Name => QuerySpec {
            text: Some("bench-000000000001".into()),
            ..QuerySpec::default()
        },
    }
}

pub(super) fn verify_all(rows: &[ResourceHeader], shape: Shape, filter: Filter) -> SuiteResult {
    oracle::headers(rows, shape, filter, 0)
}

pub(super) fn verify_after_tag_update(rows: &[ResourceHeader], shape: Shape) -> SuiteResult {
    let per_scope = shape.per_scope()?;
    let retained = (0..shape.resources()?).filter(|offset| {
        offset
            .checked_rem(per_scope)
            .is_some_and(|index| !index.is_multiple_of(4))
    });
    let mut checked = 0_usize;
    for (row, offset) in rows.iter().zip(retained) {
        oracle::headers(std::slice::from_ref(row), shape, Filter::All, offset)?;
        checked = checked
            .checked_add(1)
            .ok_or("reader oracle count overflow")?;
    }
    if checked != rows.len() {
        return Err("updated tag query returned extra rows".into());
    }
    Ok(())
}

pub(super) async fn export(
    case: &ExportCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    write::seed(case.shape, catalog, fixture, context).await?;
    fixture.state(case.state).await?;
    let reader = Reader::open(&fixture.url, ReaderOptions::default()).await?;
    let result = export_owned(case, &reader, context, &fixture.name).await;
    reader.close().await;
    result
}

async fn export_owned(
    case: &ExportCase,
    reader: &Reader,
    context: &RunContext,
    database_name: &str,
) -> SuiteResult<Observation> {
    let query = reader.prepare(QuerySpec::default())?;
    let output = context
        .scratch
        .join(format!("database-export-{database_name}.jsonl"));
    let options = ExportOptions {
        mode: if case.live {
            ExportMode::Live
        } else {
            ExportMode::Snapshot
        },
        projection: if case.records {
            ExportProjection::Records
        } else {
            ExportProjection::Headers
        },
        page: budget(case.page_rows),
        max_rows: 1_000_000,
        max_bytes: 1_073_741_824,
        ..ExportOptions::default()
    };
    let started = Instant::now();
    let summary = reader
        .export(&query, &output, options, &CancellationToken::new())
        .await?;
    let elapsed_ns = elapsed(started)?;
    let check_summary = summary.clone();
    let check_case = case.clone();
    let checked_output = output.clone();
    let checked = tokio::task::spawn_blocking(move || {
        oracle::export(&checked_output, &check_case, &check_summary)
    })
    .await;
    checked.map_err(|error| {
        format!(
            "export oracle {}: {error}",
            if error.is_panic() {
                "panicked"
            } else {
                "cancelled"
            }
        )
    })??;
    // Keep failed exports for diagnosis; successful files have been fully
    // validated and need not accumulate across hundreds of repeated cases.
    tokio::fs::remove_file(output).await?;
    Ok(Observation {
        elapsed_ns,
        operations: summary.rows,
        bytes: summary.bytes,
        checks: summary.rows.saturating_add(3),
        latencies_ns: vec![elapsed_ns],
        counters: BTreeMap::from([
            ("export_rows".into(), summary.rows),
            ("export_bytes".into(), summary.bytes),
            ("file_fsync_included".into(), 1),
        ]),
    })
}

pub(super) async fn ready(
    shape: Shape,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
    started: Instant,
) -> SuiteResult<Observation> {
    let (sweeps, write_breakdown) = write::seed_ready(shape, catalog, fixture).await?;
    let analyze_started = Instant::now();
    fixture.state(State::Analyzed).await?;
    let analyze_ns = elapsed(analyze_started)?;
    let reader_open_started = Instant::now();
    let reader = Reader::open(&fixture.url, ReaderOptions::default()).await?;
    let reader_open_ns = elapsed(reader_open_started)?;
    let query = reader.prepare(QuerySpec::default());
    let first_read_started = Instant::now();
    let result: SuiteResult<_> = match query {
        Ok(query) => reader
            .live_page(&query, None, budget(256), &CancellationToken::new())
            .await
            .map_err(Into::into),
        Err(error) => Err(error.into()),
    };
    let first_read_ns = elapsed(first_read_started)?;
    let measured_elapsed = elapsed(started);
    reader.close().await;
    let page = result?;
    let elapsed_ns = measured_elapsed?;
    oracle::headers(&page.rows, shape, Filter::All, 0)?;
    if page.rows.len() != shape.resources()?.min(256) {
        return Err("readiness first page has wrong row count".into());
    }
    crate::pipeline_oracle::check(
        &fixture.workload(shape, context)?,
        &fixture.store,
        &sweeps,
        crate::pipeline::Phase::Initial,
        0,
    )
    .await?;
    Ok(Observation {
        elapsed_ns,
        operations: u64::from(shape.scopes),
        bytes: 0,
        checks: u64::try_from(shape.resources()?)?.saturating_add(1),
        latencies_ns: vec![elapsed_ns],
        counters: BTreeMap::from([
            ("resources".into(), u64::try_from(shape.resources()?)?),
            ("schema_and_indexes_included".into(), 1),
            ("analyze_included".into(), 1),
            ("first_consumed_query_included".into(), 1),
            ("work_seed_time_ns".into(), write_breakdown.work_seed_ns),
            ("claim_time_ns".into(), write_breakdown.claim_ns),
            ("decode_time_ns".into(), write_breakdown.decode_ns),
            ("commit_ack_time_ns".into(), write_breakdown.commit_ack_ns),
            ("writer_drain_time_ns".into(), write_breakdown.drain_ns),
            (
                "commit_transaction_calls".into(),
                write_breakdown.commit_transaction_calls,
            ),
            ("analyze_time_ns".into(), analyze_ns),
            ("reader_open_time_ns".into(), reader_open_ns),
            ("first_read_time_ns".into(), first_read_ns),
        ]),
    })
}
