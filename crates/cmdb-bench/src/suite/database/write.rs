use super::{Observation, RunContext, SuiteResult, elapsed, fixture::Fixture, types::*};
use crate::{pipeline_fixture as data, pipeline_oracle as oracle};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    BatchCommit, CommitResult, PageCommit, PgStore, SweepId, WorkLease, WorkSpec,
};
use inventory_writer::{Writer, WriterHandle, WriterOptions, WriterStats};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Totals {
    pages: u64,
    bytes: u64,
    inserted: u64,
    changed: u64,
    deleted: u64,
    latencies: Vec<u64>,
}

impl Totals {
    fn add(&mut self, call: Call) -> SuiteResult {
        self.pages = self
            .pages
            .checked_add(u64::try_from(call.results.len())?)
            .ok_or("page counter overflow")?;
        self.bytes = self
            .bytes
            .checked_add(call.bytes)
            .ok_or("byte counter overflow")?;
        for result in call.results {
            if result.repeated_token {
                return Err("deterministic page continuation repeated".into());
            }
            self.inserted = self
                .inserted
                .checked_add(result.stats.resources_inserted)
                .ok_or("insert counter overflow")?;
            self.changed = self
                .changed
                .checked_add(result.stats.resources_changed)
                .ok_or("change counter overflow")?;
            self.deleted = self
                .deleted
                .checked_add(result.stats.resources_deleted)
                .ok_or("delete counter overflow")?;
        }
        self.latencies.push(call.elapsed);
        Ok(())
    }
}

struct Call {
    results: Vec<CommitResult>,
    elapsed: u64,
    bytes: u64,
}

pub(super) async fn run(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    if case.phase != Phase::Insert {
        seed(case.shape, catalog, fixture, context).await?;
    }
    if case.phase == Phase::Replay {
        let prior = WriteCase {
            phase: Phase::TagUpdate,
            ..case.clone()
        };
        phase(&prior, catalog, fixture, context).await?;
    }
    phase(case, catalog, fixture, context).await
}

pub(super) async fn seed(
    shape: Shape,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult {
    let case = WriteCase {
        shape,
        phase: Phase::Insert,
        copy_min_rows: 256,
        strategy: Strategy::Direct {
            concurrency: shape.scopes.min(8),
            pool: 8,
        },
    };
    phase(&case, catalog, fixture, context).await?;
    Ok(())
}

pub(super) async fn seed_ready(
    shape: Shape,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
) -> SuiteResult<Vec<SweepId>> {
    let case = WriteCase {
        shape,
        phase: Phase::Insert,
        copy_min_rows: 256,
        strategy: Strategy::Direct {
            concurrency: shape.scopes.min(8),
            pool: 8,
        },
    };
    let sweeps = seed_works(shape, Phase::Insert, &fixture.store).await?;
    let (totals, _) = measured(&case, catalog, fixture, &sweeps).await?;
    validate_totals(&case, &totals)?;
    Ok(sweeps)
}

pub(super) async fn seed_works(
    shape: Shape,
    phase: Phase,
    store: &PgStore,
) -> SuiteResult<Vec<SweepId>> {
    stream::iter(0..usize::from(shape.scopes))
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .and_then(|index| async move {
            let sweep = phase.pipeline().sweep(index)?;
            let scope = data::scope(index)?;
            store
                .create_sweep_manifest(&sweep, scope.account().as_str())
                .await?;
            store
                .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
                .await?;
            Ok(sweep)
        })
        .try_collect()
        .await
}

async fn phase(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    let revision = oracle::revision(&fixture.url).await?;
    let sweeps = seed_works(case.shape, case.phase, &fixture.store).await?;
    let observation = prepared(case, catalog, fixture, &sweeps).await?;
    oracle::check(
        &fixture.workload(case.shape, context)?,
        &fixture.store,
        &sweeps,
        case.phase.pipeline(),
        revision,
    )
    .await?;
    Ok(observation)
}

pub(super) async fn prepared(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    sweeps: &[SweepId],
) -> SuiteResult<Observation> {
    let started = Instant::now();
    let (totals, writer_stats) = measured(case, catalog, fixture, sweeps).await?;
    let elapsed_ns = elapsed(started)?;
    validate_totals(case, &totals)?;
    let mut counters = BTreeMap::from([
        ("resources".into(), u64::try_from(case.shape.resources()?)?),
        ("pages".into(), totals.pages),
        ("inserted".into(), totals.inserted),
        ("changed".into(), totals.changed),
        ("deleted".into(), totals.deleted),
        ("logical_input_payload_bytes".into(), totals.bytes),
        (
            "writer_pool_size".into(),
            u64::from(fixture.store.config().max_connections()),
        ),
        ("copy_min_rows".into(), u64::from(case.copy_min_rows)),
    ]);
    if let Some(stats) = writer_stats {
        add_writer_counters(&mut counters, stats);
    }
    Ok(Observation {
        elapsed_ns,
        operations: totals.pages,
        bytes: totals.bytes,
        checks: u64::try_from(case.shape.resources()?)?
            .saturating_add(totals.pages)
            .saturating_add(1),
        latencies_ns: totals.latencies,
        counters,
    })
}

async fn measured(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    sweeps: &[SweepId],
) -> SuiteResult<(Totals, Option<WriterStats>)> {
    let writer = if let Strategy::Buffered {
        lanes,
        batch_pages,
        flush_us,
        ..
    } = case.strategy
    {
        Some(Writer::start(
            Arc::clone(&fixture.store),
            WriterOptions {
                lanes,
                max_batch_pages: batch_pages,
                flush_interval_us: flush_us,
                ..WriterOptions::default()
            },
        )?)
    } else {
        None
    };
    let handle = writer.as_ref().map(Writer::handle);
    let result = rounds(case, catalog, &fixture.store, sweeps, handle.as_ref()).await;
    drop(handle);
    let drained = match writer {
        Some(writer) => {
            writer.close();
            Some(writer.drain(Duration::from_secs(30)).await)
        }
        None => None,
    };
    settle(result, drained)
}

fn settle(
    result: SuiteResult<Totals>,
    drained: Option<Result<WriterStats, inventory_writer::WriterError>>,
) -> SuiteResult<(Totals, Option<WriterStats>)> {
    match (result, drained.transpose()) {
        (Ok(totals), Ok(stats)) => {
            if let Some(stats) = stats {
                validate_writer(&totals, stats)?;
            }
            Ok((totals, stats))
        }
        (Err(error), Ok(_)) => Err(error),
        (Ok(_), Err(error)) => Err(error.into()),
        (Err(error), Err(cleanup)) => {
            Err(format!("{error}; writer drain failed: {cleanup}").into())
        }
    }
}

async fn rounds(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    sweeps: &[SweepId],
    handle: Option<&WriterHandle>,
) -> SuiteResult<Totals> {
    stream::iter(0..usize::from(case.shape.pages))
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .try_fold(Totals::default(), |mut totals, page| async move {
            let pages = prepare_pages(case, catalog, store, sweeps, page).await?;
            let calls = commit_round(case.strategy, pages, store, handle).await?;
            for call in calls {
                totals.add(call)?;
            }
            Ok(totals)
        })
        .await
}

async fn prepare_pages(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    sweeps: &[SweepId],
    page: usize,
) -> SuiteResult<Vec<BatchCommit>> {
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("DynamoDB ListTables plan missing")?;
    stream::iter(sweeps)
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .and_then(|sweep| async move {
            let lease = store
                .claim(sweep, case.phase.pipeline().timestamp(), 60_000)
                .await?
                .ok_or("missing benchmark lease")?;
            build_page(case, plan, lease, page)
        })
        .try_collect()
        .await
}

fn build_page(
    case: &WriteCase,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    lease: WorkLease,
    page: usize,
) -> SuiteResult<BatchCommit> {
    let start = page
        .checked_mul(usize::from(case.shape.rows))
        .ok_or("page offset overflow")?;
    let observations = data::decode(
        plan,
        lease.scope(),
        &data::TablePage {
            start,
            rows: usize::from(case.shape.rows),
        },
    )?;
    let tags = data::tags(&observations, start, case.phase.pipeline())?;
    let next = page.checked_add(1).ok_or("page index overflow")?;
    let done = next == usize::from(case.shape.pages);
    let next_token = if done {
        None
    } else {
        Some(u64::try_from(next)?.to_be_bytes().to_vec())
    };
    let continuation_digest = next_token
        .as_ref()
        .map(|token| <[u8; 32]>::from(Sha256::digest(token)));
    Ok(BatchCommit {
        page: PageCommit {
            lease,
            observations,
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags,
            next_token,
            continuation_digest,
            children: Vec::new(),
            done,
            observed_at_ms: case.phase.pipeline().timestamp(),
        },
        keep_ms: None,
    })
}

async fn commit_round(
    strategy: Strategy,
    pages: Vec<BatchCommit>,
    store: &PgStore,
    handle: Option<&WriterHandle>,
) -> SuiteResult<Vec<Call>> {
    match strategy {
        Strategy::Batch { batch_pages } => batches(pages, store, usize::from(batch_pages)).await,
        Strategy::Direct { concurrency, .. } | Strategy::Buffered { concurrency, .. } => {
            // Collect every result before propagating errors so admitted work is drained.
            let results = stream::iter(pages)
                .map(|page| singleton(page, store, handle))
                .buffer_unordered(usize::from(concurrency))
                .collect::<Vec<_>>()
                .await;
            results.into_iter().collect()
        }
    }
}

async fn singleton(
    page: BatchCommit,
    store: &PgStore,
    handle: Option<&WriterHandle>,
) -> SuiteResult<Call> {
    let bytes = u64::try_from(page.payload_bytes()?)?;
    let started = Instant::now();
    let result = match handle {
        Some(handle) => handle.commit_page(page.page).await?,
        None => store.commit_page(page.page).await?,
    };
    Ok(Call {
        results: vec![result],
        elapsed: elapsed(started)?,
        bytes,
    })
}

async fn batches(
    pages: Vec<BatchCommit>,
    store: &PgStore,
    batch_pages: usize,
) -> SuiteResult<Vec<Call>> {
    let count = pages.len().div_ceil(batch_pages);
    let mut pages = pages.into_iter();
    let groups: Vec<Vec<BatchCommit>> = (0..count)
        .map(|_| pages.by_ref().take(batch_pages).collect())
        .collect();
    stream::iter(groups)
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .and_then(|batch| async move {
            let bytes = batch
                .iter()
                .try_fold(0_u64, |sum, page| -> SuiteResult<_> {
                    sum.checked_add(u64::try_from(page.payload_bytes()?)?)
                        .ok_or_else(|| "batch bytes overflow".into())
                })?;
            let started = Instant::now();
            let results = store
                .commit_batch(batch)
                .await
                .map_err(|failure| failure.into_parts().1)?;
            Ok(Call {
                results: results.into_iter().map(|(result, _)| result).collect(),
                elapsed: elapsed(started)?,
                bytes,
            })
        })
        .try_collect()
        .await
}

fn validate_totals(case: &WriteCase, totals: &Totals) -> SuiteResult {
    let expected = if case.phase == Phase::Insert {
        u64::try_from(case.shape.resources()?)?
    } else {
        0
    };
    let pages = u64::from(case.shape.pages)
        .checked_mul(u64::from(case.shape.scopes))
        .ok_or("expected page count overflow")?;
    if totals.pages != pages
        || totals.inserted != expected
        || totals.changed != 0
        || totals.deleted != 0
    {
        return Err("write scenario page/resource statistics mismatch".into());
    }
    Ok(())
}

fn validate_writer(totals: &Totals, stats: WriterStats) -> SuiteResult {
    if stats.accepted_pages != totals.pages
        || stats.committed_pages != totals.pages
        || stats.aborted_pages != 0
        || stats.rejected_pages != 0
        || stats.ambiguous_pages != 0
        || stats.acknowledgement_receivers_dropped != 0
        || stats.payload_bytes_reserved != 0
        || stats.queued_commands != 0
    {
        return Err("buffered writer failed its accepted/committed/drained resource ledger".into());
    }
    Ok(())
}

fn add_writer_counters(counters: &mut BTreeMap<String, u64>, stats: WriterStats) {
    counters.extend([
        ("writer_commit_attempts".into(), stats.commit_attempts),
        ("writer_batches".into(), stats.successful_batches),
        ("writer_max_batch_pages".into(), stats.max_batch_pages),
        (
            "writer_peak_reserved_payload_bytes".into(),
            stats.max_payload_bytes_reserved,
        ),
        (
            "writer_reserved_bytes_after_drain".into(),
            stats.payload_bytes_reserved,
        ),
        ("writer_queued_after_drain".into(), stats.queued_commands),
    ]);
}
