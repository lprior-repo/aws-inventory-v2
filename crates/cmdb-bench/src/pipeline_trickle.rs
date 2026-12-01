use super::{BenchDatabase, BenchResult, Phase};
use crate::pipeline_fixture as fixture;
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::{
    catalog::runtime::{CallablePlan, RuntimeCatalog},
    inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId},
};
use inventory_engine::inventory::{
    BatchCommit, PageCommit, PgStore, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_writer::{CommitTicket, Writer, WriterOptions, WriterStats};
use std::{
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Debug)]
pub struct TrickleWorkload {
    pub database: BenchDatabase,
    pub catalog: PathBuf,
    pub rows: usize,
    pub pages: usize,
    pub batch_pages: usize,
    pub arrival_us: u64,
    pub flush_us: u64,
}

impl TrickleWorkload {
    pub fn validate(&self) -> BenchResult {
        if !(1..=97).contains(&self.rows)
            || !(1..=256).contains(&self.pages)
            || !(1..=256).contains(&self.batch_pages)
            || !(1..=1_000_000).contains(&self.arrival_us)
            || !(1..=1_000_000).contains(&self.flush_us)
        {
            return Err("invalid sql-trickle rows, page, arrival, or flush bound".into());
        }
        let max_batch_rows = self
            .rows
            .checked_mul(self.batch_pages)
            .ok_or("row count overflow")?;
        if max_batch_rows > 100_000
            || max_batch_rows
                .checked_mul(2)
                .is_none_or(|tags| tags > 50_000)
        {
            return Err("sql-trickle batch exceeds bounded commit capacity".into());
        }
        Ok(())
    }
}

pub async fn run(workload: &TrickleWorkload) -> BenchResult {
    workload.validate()?;
    let bytes = super::read_catalog(&workload.catalog)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?;
    let store = Arc::new(workload.database.create_store(registry).await?);
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("compiled catalog lacks reviewed dynamodb/ListTables")?;
    let result = run_case(workload, plan, &store).await;
    Arc::try_unwrap(store)
        .map_err(|_| "trickle writer retained store after drain")?
        .close()
        .await;
    result
}

async fn run_case(
    workload: &TrickleWorkload,
    plan: &CallablePlan<'_>,
    store: &Arc<PgStore>,
) -> BenchResult {
    let pages = prepare_pages(workload, plan, store).await?;
    let writer = Writer::start(
        Arc::clone(store),
        WriterOptions {
            queue_pages_per_lane: 256,
            max_batch_pages: u16::try_from(workload.batch_pages)?,
            flush_interval_us: workload.flush_us,
            ..WriterOptions::default()
        },
    )?;
    let handle = writer.handle();
    let started = Instant::now();
    let tickets = enqueue_pages(&handle, pages, workload.arrival_us).await?;
    let stats = settle(writer, tickets).await?;
    let elapsed = started.elapsed();
    if stats.committed_pages != u64::try_from(workload.pages)? {
        return Err("sql-trickle did not durably acknowledge every page".into());
    }
    println!(
        "sql_trickle_pages={} rows={} arrival_us={} batch_limit={} flush_us={} commit_attempts={} successful_batches={} max_batch_pages={} writer_ms={} commits_per_second={} pages_per_second={}",
        workload.pages,
        workload
            .pages
            .checked_mul(workload.rows)
            .ok_or("row count overflow")?,
        workload.arrival_us,
        workload.batch_pages,
        workload.flush_us,
        stats.commit_attempts,
        stats.successful_batches,
        stats.max_batch_pages,
        elapsed.as_millis(),
        u128::from(stats.commit_attempts)
            .checked_mul(1_000_000)
            .and_then(|rate| rate.checked_div(elapsed.as_micros().max(1)))
            .ok_or("trickle commit-rate calculation overflow")?,
        u128::from(stats.committed_pages)
            .checked_mul(1_000_000)
            .and_then(|rate| rate.checked_div(elapsed.as_micros().max(1)))
            .ok_or("trickle throughput calculation overflow")?
    );
    Ok(())
}

async fn prepare_pages(
    workload: &TrickleWorkload,
    plan: &CallablePlan<'_>,
    store: &PgStore,
) -> BenchResult<Vec<BatchCommit>> {
    let sweep = SweepId::new(format!("cmdb-sql-trickle-{}", workload.flush_us))?;
    let works = (0..workload.pages)
        .map(|index| {
            let account_index = index.checked_add(1).ok_or("account index overflow")?;
            let scope = scope(account_index)?;
            Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?)
        })
        .collect::<BenchResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let leases = store
        .claim_batch(
            &sweep,
            Phase::Initial.timestamp(),
            60_000,
            u16::try_from(workload.pages)?,
        )
        .await?;
    if leases.len() != workload.pages {
        return Err("sql-trickle lease count mismatch".into());
    }
    leases
        .into_iter()
        .enumerate()
        .map(|(index, lease)| make_page(workload, plan, index, lease))
        .collect()
}

fn make_page(
    workload: &TrickleWorkload,
    plan: &CallablePlan<'_>,
    index: usize,
    lease: inventory_engine::inventory::WorkLease,
) -> BenchResult<BatchCommit> {
    let start = index
        .checked_mul(workload.rows)
        .ok_or("sql-trickle resource index overflow")?;
    let fixture_page = fixture::TablePage {
        start,
        rows: workload.rows,
    };
    let observations = fixture::decode(plan, lease.scope(), &fixture_page)?;
    let tags = fixture::tags(&observations, start, Phase::Initial)?;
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

async fn enqueue_pages(
    handle: &inventory_writer::WriterHandle,
    pages: Vec<BatchCommit>,
    arrival_us: u64,
) -> BenchResult<Vec<inventory_writer::CommitTicket>> {
    stream::iter(pages)
        .then(|page| async move {
            tokio::time::sleep(Duration::from_micros(arrival_us)).await;
            handle
                .enqueue(page)
                .await
                .map_err(|error| -> Box<dyn Error + Send + Sync> { Box::new(error) })
        })
        .try_collect()
        .await
}

async fn settle(writer: Writer, tickets: Vec<CommitTicket>) -> BenchResult<WriterStats> {
    stream::iter(tickets)
        .map(|ticket| ticket.wait())
        .buffer_unordered(64)
        .try_collect::<Vec<_>>()
        .await?;
    Ok(writer.drain(Duration::from_secs(30)).await?)
}

fn scope(index: usize) -> BenchResult<ScopeKey> {
    let region = format!("us-east-{index}");
    Ok(ScopeKey::new(
        AccountId::parse("000000000001")?,
        Region::parse(&region)?,
        ServiceId::parse("dynamodb")?,
        OperationId::parse("ListTables")?,
        None,
    )?)
}
