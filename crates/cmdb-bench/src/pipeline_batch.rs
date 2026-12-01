use super::{BenchDatabase, BenchResult, Phase, rate};
use crate::pipeline_fixture as fixture;
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId},
};
use inventory_engine::inventory::{
    BatchCommit, PageCommit, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use std::{
    num::NonZeroUsize,
    path::PathBuf,
    time::{Duration, Instant},
};

const BATCH_SIZES: [usize; 4] = [32, 64, 128, 256];
const MAX_ROWS: usize = 10_000_000;

#[derive(Debug)]
pub struct BatchWorkload {
    pub database: BenchDatabase,
    pub catalog: PathBuf,
    pub rows: usize,
    pub batches: usize,
    pub copy_min_rows: NonZeroUsize,
}

impl BatchWorkload {
    pub fn validate(&self) -> BenchResult {
        if !(1..=97).contains(&self.rows) || self.batches == 0 {
            return Err("batch benchmark rows must be 1..97 and batches must be positive".into());
        }
        let total_pages = BATCH_SIZES
            .iter()
            .try_fold(0_usize, |total, size| {
                size.checked_mul(self.batches)
                    .and_then(|pages| total.checked_add(pages))
            })
            .ok_or("batch benchmark page count overflow")?;
        let total_rows = total_pages
            .checked_mul(self.rows)
            .filter(|rows| *rows <= MAX_ROWS)
            .ok_or("batch benchmark exceeds 10000000 resource rows")?;
        let max_batch_rows = BATCH_SIZES
            .last()
            .copied()
            .and_then(|size| size.checked_mul(self.rows))
            .ok_or("batch benchmark row count overflow")?;
        let max_batch_tags = max_batch_rows
            .checked_mul(2)
            .ok_or("batch benchmark tag count overflow")?;
        if max_batch_rows > 100_000 || max_batch_tags > 50_000 || max_batch_rows > total_rows {
            return Err("batch benchmark exceeds bounded commit row capacity".into());
        }
        Ok(())
    }
}

pub async fn run(workload: &BatchWorkload) -> BenchResult {
    workload.validate()?;
    let bytes = super::read_catalog(&workload.catalog)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?;
    let config = PgWriteConfig::default().with_copy_min_rows(workload.copy_min_rows);
    let store = workload
        .database
        .create_store_with_config(registry, config)
        .await?;
    let benchmark_catalog = &catalog;
    let store_ref = &store;
    let result = stream::iter(BATCH_SIZES)
        .map(Ok::<_, Box<dyn std::error::Error + Send + Sync>>)
        .try_fold(0_usize, |offset, size| {
            let catalog = benchmark_catalog;
            let store = store_ref;
            async move { run_size(workload, catalog, store, size, offset).await }
        })
        .await;
    store.close().await;
    result.map(|_| ())
}

async fn run_size(
    workload: &BatchWorkload,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    size: usize,
    offset: usize,
) -> BenchResult<usize> {
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("compiled catalog lacks reviewed dynamodb/ListTables")?;
    let timings = stream::iter(0..workload.batches)
        .then(|round| async move { run_batch(workload, plan, store, size, round, offset).await })
        .try_collect::<Vec<Duration>>()
        .await?;
    let elapsed = timings
        .iter()
        .try_fold(Duration::ZERO, |sum, sample| sum.checked_add(*sample))
        .ok_or("batch benchmark duration overflow")?;
    let rows = size
        .checked_mul(workload.rows)
        .and_then(|rows| rows.checked_mul(workload.batches))
        .ok_or("batch benchmark row count overflow")?;
    let mut ordered = timings;
    println!(
        "sql_batch_pages={size} batches={} rows={rows} copy_min_rows={} rows_per_second={} commit_p50_us={} commit_p99_us={} commit_sum_us={}",
        workload.batches,
        workload.copy_min_rows,
        rate(u64::try_from(rows)?, elapsed)?,
        percentile(&mut ordered, 50)?,
        percentile(&mut ordered, 99)?,
        elapsed.as_micros()
    );
    offset
        .checked_add(rows)
        .ok_or_else(|| "batch benchmark resource offset overflow".into())
}

async fn run_batch(
    workload: &BatchWorkload,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    store: &PgStore,
    size: usize,
    round: usize,
    offset: usize,
) -> BenchResult<Duration> {
    let sweep = SweepId::new(format!("cmdb-sql-batch-{size}-{round}"))?;
    let pages = prepare_pages(workload, plan, store, size, round, offset, &sweep).await?;
    let expected_rows = u64::try_from(
        size.checked_mul(workload.rows)
            .ok_or("row count overflow")?,
    )?;
    let started = Instant::now();
    let results = store.commit_batch(pages).await.map_err(|failure| {
        let (_, error) = failure.into_parts();
        error
    })?;
    let inserted = results
        .iter()
        .try_fold(0_u64, |total, (result, _)| {
            total.checked_add(result.stats.resources_inserted)
        })
        .ok_or("insert count overflow")?;
    if inserted != expected_rows {
        return Err("batch benchmark inserted row count mismatch".into());
    }
    Ok(started.elapsed())
}

async fn prepare_pages(
    workload: &BatchWorkload,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    store: &PgStore,
    size: usize,
    round: usize,
    offset: usize,
    sweep: &SweepId,
) -> BenchResult<Vec<BatchCommit>> {
    let works = (0..size)
        .map(|shard| {
            Ok(WorkSpec::new(
                sweep.clone(),
                scope(shard)?,
                None,
                Vec::new(),
            )?)
        })
        .collect::<BenchResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let leases = store
        .claim_batch(
            sweep,
            Phase::Initial.timestamp(),
            60_000,
            u16::try_from(size)?,
        )
        .await?;
    if leases.len() != size {
        return Err("batch benchmark lease count mismatch".into());
    }
    leases
        .into_iter()
        .enumerate()
        .map(|(index, lease)| build_page(workload, plan, offset, size, round, index, lease))
        .collect::<BenchResult<Vec<_>>>()
}

fn build_page(
    workload: &BatchWorkload,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    offset: usize,
    size: usize,
    round: usize,
    index: usize,
    lease: inventory_engine::inventory::WorkLease,
) -> BenchResult<BatchCommit> {
    let page_index = round
        .checked_mul(size)
        .and_then(|value| value.checked_add(index))
        .and_then(|value| value.checked_mul(workload.rows))
        .and_then(|value| offset.checked_add(value))
        .ok_or("batch benchmark page offset overflow")?;
    let fixture_page = fixture::TablePage {
        start: page_index,
        rows: workload.rows,
    };
    let observations = fixture::decode(plan, lease.scope(), &fixture_page)?;
    let tags = fixture::tags(&observations, page_index, Phase::Initial)?;
    Ok(BatchCommit {
        page: PageCommit {
            lease,
            observations,
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags,
            next_token: None,
            continuation_digest: None,
            children: Vec::new(),
            done: true,
            observed_at_ms: Phase::Initial.timestamp(),
        },
        keep_ms: None,
    })
}
fn scope(shard: usize) -> BenchResult<ScopeKey> {
    let region = format!(
        "us-east-{}",
        shard
            .checked_add(1)
            .ok_or("batch benchmark region overflow")?
    );
    Ok(ScopeKey::new(
        AccountId::parse("000000000001")?,
        Region::parse(&region)?,
        ServiceId::parse("dynamodb")?,
        OperationId::parse("ListTables")?,
        None,
    )?)
}

fn percentile(samples: &mut [Duration], percent: usize) -> BenchResult<u128> {
    samples.sort_unstable();
    let rank = samples
        .len()
        .checked_mul(percent)
        .ok_or("percentile rank overflow")?
        .div_ceil(100);
    let index = rank.saturating_sub(1);
    samples
        .get(index)
        .map(Duration::as_micros)
        .ok_or_else(|| "batch benchmark has no latency samples".into())
}
