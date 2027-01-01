use super::{
    Observation, RunContext, SuiteResult, elapsed,
    fixture::Fixture,
    types::{Phase, Shape, Strategy, SweepLayout, WriteCase},
};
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
    claim_ns: u64,
    decode_ns: u64,
    commit_ack_ns: u64,
    drain_ns: u64,
    transaction_calls: u64,
    latencies: Vec<u64>,
    max_admission_ns: u64,
    max_due_ack_ns: u64,
    over_50ms: u64,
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
        self.transaction_calls = self
            .transaction_calls
            .checked_add(1)
            .ok_or("transaction call counter overflow")?;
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
        self.max_admission_ns = self.max_admission_ns.max(call.due_admission_ns);
        let due_ack = call
            .due_admission_ns
            .checked_add(call.elapsed)
            .ok_or("ack delay overflow")?;
        self.max_due_ack_ns = self.max_due_ack_ns.max(due_ack);
        if due_ack > 50_000_000 {
            self.over_50ms = self.over_50ms.saturating_add(1);
        }
        self.latencies.push(call.elapsed);
        Ok(())
    }
}

struct Call {
    results: Vec<CommitResult>,
    elapsed: u64,
    due_admission_ns: u64,
    bytes: u64,
}

pub(super) struct ReadyWriteBreakdown {
    pub work_seed_ns: u64,
    pub claim_ns: u64,
    pub decode_ns: u64,
    pub commit_ack_ns: u64,
    pub drain_ns: u64,
    pub commit_transaction_calls: u64,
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
        pool: 8,
        layout: SweepLayout::PerScope,
        tagged: true,
    };
    phase(&case, catalog, fixture, context).await?;
    Ok(())
}

pub(super) async fn seed_ready(
    shape: Shape,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
) -> SuiteResult<(Vec<SweepId>, ReadyWriteBreakdown)> {
    let case = WriteCase {
        shape,
        phase: Phase::Insert,
        copy_min_rows: 256,
        strategy: Strategy::Direct {
            concurrency: shape.scopes.min(8),
            pool: 8,
        },
        pool: 8,
        layout: SweepLayout::PerScope,
        tagged: true,
    };
    let seed_started = Instant::now();
    let sweeps = seed_works(shape, Phase::Insert, &fixture.store).await?;
    let work_seed_ns = elapsed(seed_started)?;
    let (totals, writer_stats) = measured(&case, catalog, fixture, &sweeps).await?;
    validate_totals(&case, &totals)?;
    Ok((
        sweeps,
        ReadyWriteBreakdown {
            work_seed_ns,
            claim_ns: totals.claim_ns,
            decode_ns: totals.decode_ns,
            commit_ack_ns: totals.commit_ack_ns,
            drain_ns: totals.drain_ns,
            commit_transaction_calls: writer_stats
                .map_or(totals.transaction_calls, |stats| stats.commit_attempts),
        },
    ))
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
            let work = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
            let selection = inventory_engine::inventory::SweepSelection::from_dimensions(
                inventory_engine::inventory::SweepSelectionMode::Full,
                scope.account().clone(),
                inventory_engine::inventory::SweepPartition::Aws,
                Vec::new(),
                &[],
            )?;
            let plan = inventory_engine::inventory::SweepPlan::new(
                selection,
                *store.registry().digest(),
                std::iter::once(work.scope()),
            )?;
            store
                .create_sweep_manifest_with_plan(&sweep, scope.account(), &plan)
                .await?;
            store.seed_works(&[work]).await?;
            Ok(sweep)
        })
        .try_collect()
        .await
}

async fn seed_works_with_layout(
    shape: Shape,
    phase: Phase,
    store: &PgStore,
    layout: SweepLayout,
) -> SuiteResult<Vec<SweepId>> {
    if layout == SweepLayout::PerScope {
        return seed_works(shape, phase, store).await;
    }

    let sweep = phase.pipeline().sweep(0)?;
    let manifest_scope = data::scope_in_one_sweep(0)?;
    store
        .create_sweep_manifest(&sweep, manifest_scope.account().as_str())
        .await?;
    let works = (0..usize::from(shape.scopes))
        .map(|index| -> SuiteResult<_> {
            Ok(WorkSpec::new(
                sweep.clone(),
                data::scope_in_one_sweep(index)?,
                None,
                Vec::new(),
            )?)
        })
        .collect::<SuiteResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    Ok(vec![sweep; usize::from(shape.scopes)])
}

async fn phase(
    case: &WriteCase,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    let revision = oracle::revision(&fixture.url).await?;
    let sweeps =
        seed_works_with_layout(case.shape, case.phase, &fixture.store, case.layout).await?;
    let observation = prepared(case, catalog, fixture, &sweeps).await?;
    let mut workload = fixture.workload(case.shape, context)?;
    workload.same_account = case.layout == SweepLayout::OneSweep;
    workload.tagged = case.tagged;
    oracle::check(
        &workload,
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
    let wal = fixture.wal_position().await?;
    let started = Instant::now();
    let (totals, writer_stats) = measured(case, catalog, fixture, sweeps).await?;
    let elapsed_ns = elapsed(started)?;
    validate_totals(case, &totals)?;
    let mut counters = BTreeMap::from([
        (
            "cluster_wal_insert_bytes".into(),
            fixture.wal_delta(wal).await?,
        ),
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
        ("postgres_pool_connections".into(), u64::from(case.pool)),
        ("sweep_scopes".into(), u64::from(case.shape.scopes)),
        (
            "single_sweep".into(),
            u64::from(case.layout == SweepLayout::OneSweep),
        ),
        ("tagged_writes".into(), u64::from(case.tagged)),
        (
            "writer_lane_count".into(),
            match case.strategy {
                Strategy::Buffered { lanes, .. } => u64::from(lanes),
                Strategy::Direct { .. } | Strategy::Batch { .. } => 0,
            },
        ),
        (
            "writer_flush_interval_us".into(),
            match case.strategy {
                Strategy::Buffered { flush_us, .. } => flush_us,
                Strategy::Direct { .. } | Strategy::Batch { .. } => 0,
            },
        ),
        (
            "writer_batch_limit_pages".into(),
            match case.strategy {
                Strategy::Batch { batch_pages } | Strategy::Buffered { batch_pages, .. } => {
                    u64::from(batch_pages)
                }
                Strategy::Direct { .. } => 1,
            },
        ),
        ("claim_time_ns".into(), totals.claim_ns),
        ("decode_time_ns".into(), totals.decode_ns),
        ("commit_ack_time_ns".into(), totals.commit_ack_ns),
        ("writer_drain_time_ns".into(), totals.drain_ns),
        (
            "commit_transaction_calls".into(),
            writer_stats.map_or(totals.transaction_calls, |stats| stats.commit_attempts),
        ),
    ]);
    if let Strategy::Buffered {
        arrival_us: Some(us),
        ..
    } = case.strategy
    {
        counters.extend([
            ("arrival_interval_us".into(), us),
            ("scheduled_pages".into(), u64::from(case.shape.scopes)),
            ("max_due_to_admission_ns".into(), totals.max_admission_ns),
            ("max_due_to_ack_ns".into(), totals.max_due_ack_ns),
            ("due_to_ack_over_50ms".into(), totals.over_50ms),
        ]);
    }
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
    let drain_started = Instant::now();
    let drained = match writer {
        Some(present_writer) => {
            present_writer.close();
            Some(present_writer.drain(Duration::from_secs(30)).await)
        }
        None => None,
    };
    let drain_ns = if drained.is_some() {
        elapsed(drain_started)?
    } else {
        0
    };
    let (mut totals, stats) = settle(result, drained)?;
    totals.drain_ns = drain_ns;
    Ok((totals, stats))
}

fn settle(
    result: SuiteResult<Totals>,
    drained: Option<Result<WriterStats, inventory_writer::WriterError>>,
) -> SuiteResult<(Totals, Option<WriterStats>)> {
    match (result, drained.transpose()) {
        (Ok(totals), Ok(stats)) => {
            if let Some(present_stats) = stats {
                validate_writer(&totals, &present_stats)?;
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
            let prepared = prepare_pages(case, catalog, store, sweeps, page).await?;
            totals.claim_ns = totals
                .claim_ns
                .checked_add(prepared.claim_ns)
                .ok_or("claim duration overflow")?;
            totals.decode_ns = totals
                .decode_ns
                .checked_add(prepared.decode_ns)
                .ok_or("decode duration overflow")?;
            let round_started = Instant::now();
            let calls = commit_round(case.strategy, prepared.pages, store, handle).await?;
            totals.commit_ack_ns = totals
                .commit_ack_ns
                .checked_add(elapsed(round_started)?)
                .ok_or("commit/ack duration overflow")?;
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
) -> SuiteResult<PreparedPages> {
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("DynamoDB ListTables plan missing")?;
    let mut prepared = PreparedPages {
        pages: Vec::with_capacity(sweeps.len()),
        claim_ns: 0,
        decode_ns: 0,
    };
    for sweep in sweeps {
        let started = Instant::now();
        let lease = store
            .claim(sweep, case.phase.pipeline().timestamp(), 60_000)
            .await?
            .ok_or("missing benchmark lease")?;
        prepared.claim_ns = prepared
            .claim_ns
            .checked_add(elapsed(started)?)
            .ok_or("claim duration overflow")?;
        let next_started = Instant::now();
        prepared.pages.push(build_page(case, plan, lease, page)?);
        prepared.decode_ns = prepared
            .decode_ns
            .checked_add(elapsed(next_started)?)
            .ok_or("decode duration overflow")?;
    }
    Ok(prepared)
}

struct PreparedPages {
    pages: Vec<BatchCommit>,
    claim_ns: u64,
    decode_ns: u64,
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
    let tags = if case.tagged {
        data::tags(&observations, start, case.phase.pipeline())?
    } else {
        Vec::new()
    };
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
        Strategy::Buffered {
            concurrency,
            arrival_us: Some(us),
            ..
        } => {
            let resolved_handle = handle.ok_or("scheduled case needs a writer")?;
            let start = Instant::now();
            let results = stream::iter(pages.into_iter().enumerate())
                .map(|(index, page)| async move {
                    let bytes = u64::try_from(page.payload_bytes()?)?;
                    let offset = us
                        .checked_mul(u64::try_from(index)?)
                        .ok_or("arrival overflow")?;
                    let due = start
                        .checked_add(Duration::from_micros(offset))
                        .ok_or("deadline overflow")?;
                    if due > Instant::now() {
                        tokio::time::sleep_until(due.into()).await;
                    }
                    let ticket = resolved_handle.enqueue(page).await?;
                    let accepted = Instant::now();
                    let result = ticket.wait().await?.0;
                    Ok(Call {
                        results: vec![result],
                        elapsed: elapsed(accepted)?,
                        due_admission_ns: u64::try_from(
                            accepted.saturating_duration_since(due).as_nanos(),
                        )?,
                        bytes,
                    })
                })
                .buffer_unordered(usize::from(concurrency))
                .collect::<Vec<SuiteResult<_>>>()
                .await;
            results.into_iter().collect()
        }
        Strategy::Direct { concurrency, .. } | Strategy::Buffered { concurrency, .. } => {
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
        Some(present_handle) => present_handle.commit_page(page.page).await?,
        None => store.commit_page(page.page).await?,
    };
    Ok(Call {
        results: vec![result],
        due_admission_ns: 0,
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
    let mut pages_iter = pages.into_iter();
    let groups: Vec<Vec<BatchCommit>> = (0..count)
        .map(|_| pages_iter.by_ref().take(batch_pages).collect())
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
                due_admission_ns: 0,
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

fn validate_writer(totals: &Totals, stats: &WriterStats) -> SuiteResult {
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
    let average_fill_milli = stats
        .committed_pages
        .checked_mul(1_000)
        .and_then(|pages| pages.checked_div(stats.successful_batches.max(1)))
        .unwrap_or(u64::MAX);
    counters.extend([
        ("writer_commit_attempts".into(), stats.commit_attempts),
        ("writer_batches".into(), stats.successful_batches),
        ("writer_max_batch_pages".into(), stats.max_batch_pages),
        (
            "writer_successful_batch_fill_milli".into(),
            average_fill_milli,
        ),
        ("writer_accepted_pages".into(), stats.accepted_pages),
        ("writer_committed_pages".into(), stats.committed_pages),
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
