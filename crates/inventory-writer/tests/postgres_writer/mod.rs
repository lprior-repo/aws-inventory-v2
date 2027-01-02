#[path = "../../../engine/tests/postgres_support/catalog_store.rs"]
mod catalog_store;
mod contracts;
mod fences;
mod handle_store;
mod ordering;
mod terminals;
mod unknown_commit;

use crate::support::{self, TestResult};
use inventory_core::inventory::{AccountId, Kind, Observation, ResourceId, ResourceKey};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{
    BatchCommit, DatabaseUrl, FleetLease, FleetOwner, InventoryStore, PgStore, PgWriteConfig,
    SchemaRegistry, StoreError, SweepId, WorkLease,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_writer::{Writer, WriterOptions};
use sha2::Digest;
use sqlx::PgPool;
use std::{collections::BTreeMap, sync::Arc, time::Duration};

const ACCOUNT: &str = "123456789012";
const GRACE: Duration = Duration::from_secs(5);

struct Fixture {
    store: Arc<PgStore>,
    pool: PgPool,
    database: TestDatabase,
}

impl Fixture {
    async fn new(config: PgWriteConfig) -> TestResult<Self> {
        let (registry, _) = support::catalog::registry(1, None)?;
        Self::with_registry(config, registry).await
    }

    async fn with_registry(config: PgWriteConfig, registry: SchemaRegistry) -> TestResult<Self> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let url = DatabaseUrl::parse(database.url())?;
        let store = Arc::new(PgStore::create(&url, registry, config).await?);
        let pool = PgPool::connect(database.url()).await?;
        Ok(Self {
            store,
            pool,
            database,
        })
    }

    async fn finish(self) -> TestResult {
        Arc::try_unwrap(self.store)
            .map_err(|_| "writer retained PgStore after drain")?
            .close()
            .await;
        self.pool.close().await;
        self.database.finish().await?;
        Ok(())
    }

    fn writer(&self, pages: u16) -> TestResult<Writer> {
        Ok(Writer::start(
            Arc::clone(&self.store),
            WriterOptions {
                lanes: 1,
                max_batch_pages: pages,
                flush_interval_us: 1_000_000,
                ..WriterOptions::default()
            },
        )?)
    }

    async fn pages(&self, account: &str, count: u16) -> TestResult<Vec<BatchCommit>> {
        self.pages_with(self.store.as_ref(), account, count).await
    }

    async fn pages_with(
        &self,
        store: &impl InventoryStore,
        account: &str,
        count: u16,
    ) -> TestResult<Vec<BatchCommit>> {
        let works = (0..usize::from(count))
            .map(|index| support::work(account, index))
            .collect::<TestResult<Vec<_>>>()?;
        store.seed_works(&works).await?;
        let sweep = SweepId::new(format!("writer-{account}"))?;
        let leases = store.claim_batch(&sweep, 100, 60_000, count).await?;
        if leases.len() != usize::from(count) {
            return Err("missing PostgreSQL leases".into());
        }
        leases
            .into_iter()
            .enumerate()
            .map(|(index, lease)| page(lease, index))
            .collect()
    }

    async fn fleet(&self, owner: u8) -> TestResult<FleetLease> {
        let parsed_owner = FleetOwner::parse(&format!("00000000-0000-0000-0000-{owner:012}"))?;
        Ok(self
            .store
            .claim_fleet(
                &AccountId::parse(ACCOUNT)?,
                &parsed_owner,
                &[23; 32],
                60_000,
            )
            .await?
            .ok_or("fixture fleet lease absent")?)
    }

    async fn counts(&self) -> TestResult<(i64, i64, i64, i64)> {
        Ok(sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.resources),\
            (SELECT count(*) FROM inventory.projection_outbox),\
            (SELECT count(*) FROM inventory.work_queue WHERE state=2),\
            (SELECT count(*) FROM inventory.resource_scopes)",
        )
        .fetch_one(&self.pool)
        .await?)
    }
}

async fn run(check: impl AsyncFn(&Fixture) -> TestResult) -> TestResult {
    run_config(PgWriteConfig::new(4)?, check).await
}

async fn run_two_kinds(check: impl AsyncFn(&Fixture) -> TestResult) -> TestResult {
    let (registry, _) = support::catalog::registry(2, None)?;
    run_fixture(
        Fixture::with_registry(PgWriteConfig::new(4)?, registry).await?,
        check,
    )
    .await
}

async fn run_config(
    config: PgWriteConfig,
    check: impl AsyncFn(&Fixture) -> TestResult,
) -> TestResult {
    run_fixture(Fixture::new(config).await?, check).await
}

async fn run_fixture(fixture: Fixture, check: impl AsyncFn(&Fixture) -> TestResult) -> TestResult {
    let result = check(&fixture).await;
    tokio::task::yield_now().await;
    let cleanup = fixture.finish().await;
    if result.is_ok() {
        cleanup?;
    }
    result
}

fn continuation(item: &mut BatchCommit, token: &[u8]) {
    item.page.done = false;
    item.page.next_token = Some(token.to_vec());
    item.page.continuation_digest = Some(sha2::Sha256::digest(token).into());
}

fn page(lease: WorkLease, index: usize) -> TestResult<BatchCommit> {
    let mut item = support::page(lease, 101);
    let key = ResourceKey {
        account: item.page.lease.scope().account().clone(),
        region: item.page.lease.scope().region().clone(),
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse(&format!("item-{index}"))?,
    };
    let fields = [
        (2, Value::Int(101)),
        (4, Value::Text(key.id.as_str().to_owned())),
    ]
    .into_iter()
    .map(|(field, value)| Ok((Key::Field(FieldId::new(field)?), value)))
    .collect::<TestResult<BTreeMap<_, _>>>()?;
    item.page.observations.push(Observation::new(
        key,
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?);
    Ok(item)
}

async fn wait_for_lock(pool: &PgPool) -> TestResult {
    tokio::time::timeout(GRACE, async {
        loop {
            let blocked: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity \
                WHERE datname=current_database() AND pid<>pg_backend_pid() AND wait_event_type='Lock')")
                .fetch_one(pool).await?;
            if blocked { return Ok::<_, Box<dyn std::error::Error>>(()); }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await??;
    Ok(())
}
