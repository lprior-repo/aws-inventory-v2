use super::{BenchDatabase, BenchResult, Phase};
use crate::pipeline_fixture as fixture;
use futures_util::{StreamExt, stream};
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
    let (tickets, enqueue_error) = enqueue_pages(&handle, pages, workload.arrival_us).await;
    let settled = settle(writer, tickets).await;
    if let Some(error) = enqueue_error {
        return Err(match settled {
            Ok(_) => error,
            Err(drain_error) => format!(
                "sql-trickle enqueue failed: {error}; writer drain also failed: {drain_error}"
            )
            .into(),
        });
    }
    let stats = settled?;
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
) -> (Vec<inventory_writer::CommitTicket>, Option<Box<dyn Error + Send + Sync>>) {
    let mut tickets = Vec::with_capacity(pages.len());
    for page in pages {
        tokio::time::sleep(Duration::from_micros(arrival_us)).await;
        match handle.enqueue(page).await {
            Ok(ticket) => tickets.push(ticket),
            Err(error) => return (tickets, Some(error.into())),
        }
    }
    (tickets, None)
}

async fn settle(writer: Writer, tickets: Vec<CommitTicket>) -> BenchResult<WriterStats> {
    let outcomes = stream::iter(tickets)
        .map(|ticket| ticket.wait())
        .buffer_unordered(64)
        .fold(Vec::new(), |mut outcomes, outcome| async move {
            outcomes.push(outcome);
            outcomes
        })
        .await;
    let mut commit_error = None;
    for outcome in outcomes {
        if commit_error.is_none() && let Err(error) = outcome {
            commit_error = Some(error.to_string());
        }
    }
    let drained = writer.drain(Duration::from_secs(30)).await;
    match (commit_error, drained) {
        (None, Ok(stats)) => Ok(stats),
        (None, Err(drain_error)) => {
            Err(format!("sql-trickle writer drain failed: {drain_error}").into())
        }
        (Some(commit_error), Ok(_)) => {
            Err(format!("sql-trickle commit failed: {commit_error}").into())
        }
        (Some(commit_error), Err(drain_error)) => Err(format!(
            "sql-trickle commit failed: {commit_error}; writer drain also failed: {drain_error}"
        )
        .into()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_harness::postgres::{TestDatabase, admin_url};
    use sqlx::PgPool;

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn rejected_page_commit_still_drains_remaining_pages() -> BenchResult {
        let directory = tempfile::tempdir()?;
        let database = TestDatabase::create(&admin_url()?).await?;
        let outcome = rejected_page_state(directory.path(), database.url()).await;
        let cleanup = database.finish().await;
        outcome?;
        cleanup?;
        Ok(())
    }

    async fn rejected_page_state(directory: &std::path::Path, url: &str) -> BenchResult {
        let bytes = crate::pipeline_test_catalog::bytes()?;
        let catalog_path = directory.join("trickle.catalog");
        std::fs::write(&catalog_path, &bytes)?;
        let pool = PgPool::connect(url).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.reject_region() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.region='us-east-2' THEN RAISE EXCEPTION 'fixture-rejected-region'; END IF; RETURN NEW; END $$",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE TRIGGER reject_region BEFORE INSERT ON inventory.resources FOR EACH ROW EXECUTE FUNCTION inventory.reject_region()",
        )
        .execute(&pool)
        .await?;
        let workload = TrickleWorkload {
            database: BenchDatabase::parse(url)?,
            catalog: catalog_path,
            rows: 2,
            pages: 4,
            batch_pages: 1,
            arrival_us: 500,
            flush_us: 500_000,
        };
        let error = run(&workload)
            .await
            .err()
            .ok_or("rejected sql-trickle page commit unexpectedly succeeded")?;
        assert!(
            error.to_string().contains("group commit outcome may be durable"),
            "{error}"
        );
        let completed: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_queue WHERE state=2")
                .fetch_one(&pool)
                .await?;
        assert_eq!(completed, 3);
        pool.close().await;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn closed_writer_drains_pages_accepted_before_enqueue_failure() -> BenchResult {
        let database = TestDatabase::create(&admin_url()?).await?;
        let outcome = closed_writer_state(database.url()).await;
        let cleanup = database.finish().await;
        outcome?;
        cleanup?;
        Ok(())
    }

    async fn closed_writer_state(url: &str) -> BenchResult {
        let bytes = crate::pipeline_test_catalog::bytes()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let plan = catalog
            .lookup("dynamodb", "ListTables")
            .ok_or("compiled catalog lacks reviewed dynamodb/ListTables")?;
        let database = BenchDatabase::parse(url)?;
        let store = Arc::new(
            database
                .create_store(SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?)
                .await?,
        );
        let workload = TrickleWorkload {
            database: BenchDatabase::parse(url)?,
            catalog: PathBuf::new(),
            rows: 2,
            pages: 2,
            batch_pages: 1,
            arrival_us: 500,
            flush_us: 500_000,
        };
        let mut pages = prepare_pages(&workload, plan, &store).await?;
        let writer = Writer::start(
            Arc::clone(&store),
            WriterOptions {
                queue_pages_per_lane: 256,
                max_batch_pages: 1,
                flush_interval_us: workload.flush_us,
                ..WriterOptions::default()
            },
        )?;
        let handle = writer.handle();
        let first = pages.remove(0);
        let ticket = handle.enqueue(first).await?;
        writer.close();
        let (rest, enqueue_error) = enqueue_pages(&handle, pages, 0).await;
        assert!(rest.is_empty(), "closed writer accepted an extra page");
        let error = enqueue_error.ok_or("closed writer unexpectedly accepted work")?;
        assert!(
            error.to_string().contains("group writer is not accepting work"),
            "{error}"
        );
        // close() stops admission but the already-accepted page is committed by
        // drain; waiting the ticket first would block until that drain runs.
        let stats = writer.drain(Duration::from_secs(30)).await?;
        assert_eq!(stats.committed_pages, 1);
        let _ack = ticket.wait().await?;
        Arc::try_unwrap(store)
            .map_err(|_| "test store was retained after drain")?
            .close()
            .await;
        Ok(())
    }
}
