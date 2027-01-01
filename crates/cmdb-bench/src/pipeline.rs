use super::{pipeline_fixture as fixture, pipeline_native as native, pipeline_oracle as oracle};
use futures_util::{StreamExt, TryStreamExt, stream};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    BatchCommit, ChangeStats, DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SchemaRegistry,
    SweepId, WorkLease, WorkSpec,
};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection};
use std::{
    error::Error,
    fmt,
    io::Read,
    path::PathBuf,
    time::{Duration, Instant},
};
#[cfg(test)]
#[path = "pipeline_drain_tests.rs"]
mod drain_tests;

pub(super) type BenchResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;
const MAX_PAGES: usize = 100_000;
const MAX_ROWS: usize = 10_000_000;
const CREATE_LOCK_SQL: &str =
    "SELECT pg_advisory_lock(hashtextextended('cmdb-bench.pipeline.create',0))";
const CREATE_UNLOCK_SQL: &str =
    "SELECT pg_advisory_unlock(hashtextextended('cmdb-bench.pipeline.create',0))";

#[path = "pipeline_batch.rs"]
mod batch;
pub(super) use batch::{BatchWorkload, run as run_batch};

#[path = "pipeline_trickle.rs"]
mod trickle;
pub(super) use trickle::{TrickleWorkload, run as run_trickle};

#[derive(Clone)]
pub(super) struct BenchDatabase {
    dsn: String,
}

impl BenchDatabase {
    pub fn parse(value: &str) -> Result<Self, inventory_engine::inventory::StoreError> {
        DatabaseUrl::parse(value)?;
        Ok(Self {
            dsn: value.to_owned(),
        })
    }

    pub fn dsn(&self) -> &str {
        &self.dsn
    }

    async fn create_store(&self, registry: SchemaRegistry) -> BenchResult<PgStore> {
        self.create_store_with_config(registry, PgWriteConfig::default())
            .await
    }

    async fn create_store_with_config(
        &self,
        registry: SchemaRegistry,
        config: PgWriteConfig,
    ) -> BenchResult<PgStore> {
        let url = DatabaseUrl::parse(&self.dsn)?;
        let mut lock = PgConnection::connect(&self.dsn).await?;
        tokio::time::timeout(
            Duration::from_secs(60),
            sqlx::query(CREATE_LOCK_SQL).execute(&mut lock),
        )
        .await??;
        let created = PgStore::create_fresh(&url, registry, config).await;
        let released: BenchResult = async {
            let unlocked: bool = tokio::time::timeout(
                Duration::from_secs(10),
                sqlx::query_scalar(CREATE_UNLOCK_SQL).fetch_one(&mut lock),
            )
            .await??;
            if !unlocked {
                return Err("benchmark creation lock was not held".into());
            }
            lock.close().await?;
            Ok(())
        }
        .await;
        match (created, released) {
            (Ok(store), Ok(())) => Ok(store),
            (Ok(store), Err(error)) => {
                store.close().await;
                Err(error)
            }
            (Err(error), Ok(())) => Err(error.into()),
            (Err(error), Err(cleanup)) => {
                Err(format!("{error}; unlocking benchmark database failed: {cleanup}").into())
            }
        }
    }
}

impl fmt::Debug for BenchDatabase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BenchDatabase(redacted)")
    }
}

#[derive(Clone, Debug)]
pub(super) struct Workload {
    pub database: BenchDatabase,
    pub catalog: PathBuf,
    pub pages: usize,
    pub rows: usize,
    pub concurrency: usize,
    pub same_account: bool,
    pub tagged: bool,
    pub graph: Option<native::Target>,
}

impl Workload {
    pub fn validate(&self) -> BenchResult {
        if self.pages == 0
            || self.pages > MAX_PAGES
            || self.rows > 1000
            || !(1..=64).contains(&self.concurrency)
        {
            return Err("pages must be 1..100000, rows/page 0..1000, concurrency 1..64".into());
        }
        let total = self.resources()?;
        if total > MAX_ROWS {
            return Err("workload exceeds 10000000 resources".into());
        }
        if let Some(target) = &self.graph {
            target.validate()?;
            if total == 0 {
                return Err("native graph scenario requires at least one resource".into());
            }
        }
        Ok(())
    }
    pub fn rows_per_scope(&self) -> BenchResult<usize> {
        self.pages
            .checked_mul(self.rows)
            .ok_or_else(|| "resource count overflow".into())
    }
    pub fn resources(&self) -> BenchResult<usize> {
        self.rows_per_scope()?
            .checked_mul(self.concurrency)
            .ok_or_else(|| "resource count overflow".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Initial,
    TagUpdate,
    Replay,
}
impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::TagUpdate => "tag_update",
            Self::Replay => "duplicate_replay",
        }
    }
    pub(super) fn sweep(self, shard: usize) -> BenchResult<SweepId> {
        Ok(SweepId::new(format!("cmdb-bench-{}-{shard}", self.name()))?)
    }
    pub fn timestamp(self) -> i64 {
        match self {
            Self::Initial => 1000,
            Self::TagUpdate => 2000,
            Self::Replay => 3000,
        }
    }
}

#[derive(Default)]
struct Totals {
    pages: u64,
    inserted: u64,
    changed: u64,
    deleted: u64,
    decode: Duration,
    commit: Duration,
}
impl Totals {
    fn add(&mut self, stats: ChangeStats, decode: Duration, commit: Duration) -> BenchResult {
        self.pages = self.pages.checked_add(1).ok_or("page counter overflow")?;
        self.inserted = self
            .inserted
            .checked_add(stats.resources_inserted)
            .ok_or("insert counter overflow")?;
        self.changed = self
            .changed
            .checked_add(stats.resources_changed)
            .ok_or("change counter overflow")?;
        self.deleted = self
            .deleted
            .checked_add(stats.resources_deleted)
            .ok_or("delete counter overflow")?;
        self.decode = self
            .decode
            .checked_add(decode)
            .ok_or("decode duration overflow")?;
        self.commit = self
            .commit
            .checked_add(commit)
            .ok_or("commit duration overflow")?;
        Ok(())
    }
}

pub(super) fn initial_page(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    lease: WorkLease,
    page: &fixture::TablePage,
) -> BenchResult<BatchCommit> {
    let observations = fixture::decode(plan, lease.scope(), page)?;
    let tags = fixture::tags(&observations, page.start, Phase::Initial)?;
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

fn read_catalog(path: &std::path::Path) -> BenchResult<Vec<u8>> {
    let limit = inventory_core::catalog::MAX_CATALOG_BYTES;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(u64::try_from(limit)?.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("catalog exceeds the runtime catalog bound".into());
    }
    Ok(bytes)
}

pub(super) async fn run(workload: Workload) -> BenchResult {
    workload.validate()?;
    let bytes = read_catalog(&workload.catalog)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    if catalog.lookup("dynamodb", "ListTables").is_none() {
        return Err("compiled catalog lacks reviewed dynamodb/ListTables; compile current embedded catalog first".into());
    }
    if let Some(target) = &workload.graph {
        native::require_fresh(target).await?;
    }
    let registry = SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?;
    let started = Instant::now();
    let store = workload.database.create_store(registry).await?;
    println!(
        "pipeline_setup_us={} resources={} pages_per_scope={} rows_per_page={} concurrency={} max_inflight_rows={} root_drain_work_measured=false allocation_profile=not_collected inflight_error_policy=drain_all durability=production_defaults database=redacted",
        started.elapsed().as_micros(),
        workload.resources()?,
        workload.pages,
        workload.rows,
        workload.concurrency,
        workload
            .rows
            .checked_mul(workload.concurrency)
            .ok_or("inflight bound overflow")?,
    );
    let result = stream::iter([Phase::Initial, Phase::TagUpdate, Phase::Replay])
        .then(|phase| run_phase(&workload, &catalog, &store, phase))
        .try_fold((), |(), ()| async { Ok(()) })
        .await;
    store.close().await;
    result
}

async fn prepare_phase_works(
    workload: &Workload,
    phase: Phase,
    store: &PgStore,
) -> BenchResult<Vec<SweepId>> {
    let mut sweeps = Vec::with_capacity(workload.concurrency);
    for shard in 0..workload.concurrency {
        let sweep = phase.sweep(shard)?;
        let work = WorkSpec::new(
            sweep.clone(),
            fixture::workload_scope(shard, workload.same_account)?,
            None,
            Vec::new(),
        )?;
        store.seed_works(&[work]).await?;
        sweeps.push(sweep);
    }
    Ok(sweeps)
}

fn validate_phase_totals(
    phase: Phase,
    expected_inserted: u64,
    expected_pages: u64,
    totals: &Totals,
) -> BenchResult {
    if totals.inserted != expected_inserted
        || totals.changed != 0
        || totals.deleted != 0
        || totals.pages != expected_pages
    {
        return Err(format!(
            "{} commit statistics mismatch: pages={} inserted={} changed={} deleted={}",
            phase.name(),
            totals.pages,
            totals.inserted,
            totals.changed,
            totals.deleted
        )
        .into());
    }
    Ok(())
}

async fn run_phase(
    workload: &Workload,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    phase: Phase,
) -> BenchResult {
    let sweeps = prepare_phase_works(workload, phase, store).await?;
    let revision_before = oracle::revision(workload.database.dsn()).await?;
    let started = Instant::now();
    let totals = stream::iter(0..workload.pages)
        .then(|page| run_round(workload, catalog, store, &sweeps, (phase, page)))
        .try_fold(Totals::default(), |mut total, round| async move {
            round
                .into_iter()
                .try_for_each(|(stats, decode, commit)| total.add(stats, decode, commit))?;
            Ok(total)
        })
        .await?;
    let elapsed = started.elapsed();
    let expected_inserted = if phase == Phase::Initial {
        u64::try_from(workload.resources()?)?
    } else {
        0
    };
    let expected_pages = u64::try_from(
        workload
            .pages
            .checked_mul(workload.concurrency)
            .ok_or("page count overflow")?,
    )?;
    validate_phase_totals(phase, expected_inserted, expected_pages, &totals)?;
    oracle::check(workload, store, &sweeps, phase, revision_before).await?;
    println!(
        "pipeline_phase={} pages={} resources={} inserted={} changed={} deleted={} wall_us={} pages_per_second={} resources_per_second={} decode_caller_sum_us={} commit_caller_sum_us={} rate_clock=wall_after_seed_before_oracles rate_scope=end_to_end_phase_with_concurrency sum_scope=per_page_caller_time_summed_over_concurrent_pages commit_scope=store_commit_call_including_writer_queue_wait_no_service_time timings_include=fixture_generation_decode_tag_normalization_claim_commit timings_exclude=seed_state_oracles_native_projection",
        phase.name(),
        totals.pages,
        workload.resources()?,
        totals.inserted,
        totals.changed,
        totals.deleted,
        elapsed.as_micros(),
        rate(expected_pages, elapsed)?,
        rate(u64::try_from(workload.resources()?)?, elapsed)?,
        totals.decode.as_micros(),
        totals.commit.as_micros()
    );
    if let Some(target) = &workload.graph {
        native::consume_and_check(workload, store, target, phase).await?;
    }
    Ok(())
}

pub(super) fn rate(count: u64, duration: Duration) -> BenchResult<String> {
    if duration.is_zero() {
        return Ok("unavailable".to_owned());
    }
    Ok(format!(
        "{:.3}",
        f64::from(u32::try_from(count)?) / duration.as_secs_f64()
    ))
}

type PageResult = (ChangeStats, Duration, Duration);
async fn run_round(
    workload: &Workload,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    sweeps: &[SweepId],
    (phase, page): (Phase, usize),
) -> BenchResult<Vec<PageResult>> {
    let leases = stream::iter(sweeps)
        .then(|sweep| async move {
            let lease: BenchResult<WorkLease> = store
                .claim(sweep, phase.timestamp(), 60_000)
                .await?
                .ok_or_else(|| "benchmark work lease is missing".into());
            lease
        })
        .try_collect::<Vec<WorkLease>>()
        .await?;
    let results = stream::iter(leases)
        .map(|lease| commit(workload, catalog, store, lease, phase, page))
        .buffer_unordered(workload.concurrency)
        .collect::<Vec<_>>()
        .await;
    results.into_iter().collect()
}

async fn commit(
    workload: &Workload,
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    lease: WorkLease,
    phase: Phase,
    page: usize,
) -> BenchResult<PageResult> {
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("ListTables plan disappeared")?;
    let fixture = fixture::TablePage {
        start: page
            .checked_mul(workload.rows)
            .ok_or("page offset overflow")?,
        rows: workload.rows,
    };
    let started = Instant::now();
    let observations = fixture::decode(plan, lease.scope(), &fixture)?;
    let tags = fixture::tags(&observations, fixture.start, phase)?;
    let decode = started.elapsed();
    let next_page = page.checked_add(1).ok_or("page index overflow")?;
    let done = next_page == workload.pages;
    let next_token = if done {
        None
    } else {
        Some(u64::try_from(next_page)?.to_be_bytes().to_vec())
    };
    let continuation_digest = next_token
        .as_ref()
        .map(|token| <[u8; 32]>::from(Sha256::digest(token)));
    let next_started = Instant::now();
    let result = store
        .commit_page(PageCommit {
            lease,
            observations,
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags,
            next_token,
            continuation_digest,
            children: Vec::new(),
            done,
            observed_at_ms: phase.timestamp(),
        })
        .await?;
    if result.repeated_token {
        return Err("deterministic distinct page token was repeated".into());
    }
    Ok((result.stats, decode, next_started.elapsed()))
}
