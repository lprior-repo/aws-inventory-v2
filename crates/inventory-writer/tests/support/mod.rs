#[path = "../../../engine/tests/postgres_support/mod.rs"]
pub mod catalog;

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{BatchCommit, PageCommit, SweepId, WorkLease, WorkSpec};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub fn work(account: &str, index: usize) -> TestResult<WorkSpec> {
    Ok(WorkSpec::new(
        SweepId::new(format!("writer-{account}"))?,
        ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse(&format!("us-east-{index}"))?,
            ServiceId::parse("example")?,
            OperationId::parse("ListThings0")?,
            None,
        )?,
        None,
        Vec::new(),
    )?)
}

#[allow(dead_code, reason = "the writer actor tests use detached lease values")]
pub async fn leases(account: &str, count: usize) -> TestResult<Vec<WorkLease>> {
    use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig};
    use inventory_harness::postgres::{TestDatabase, admin_url};

    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = catalog::registry(1, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let works = (0..count)
        .map(|index| work(account, index))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let sweep = SweepId::new(format!("writer-{account}"))?;
    let leases = store
        .claim_batch(&sweep, 100, 60_000, u16::try_from(count)?)
        .await?;
    store.close().await;
    database.finish().await?;
    if leases.len() != count {
        return Err("missing writer actor fixture leases".into());
    }
    Ok(leases)
}

pub fn page(lease: WorkLease, sequence: i64) -> BatchCommit {
    BatchCommit {
        page: PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: Vec::new(),
            done: true,
            observed_at_ms: sequence,
        },
        keep_ms: None,
    }
}
