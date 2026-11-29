#[path = "../../../engine/tests/postgres_support/mod.rs"]
pub mod catalog;

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    BatchCommit, BinaryStore, PageCommit, SweepId, WorkLease, WorkSpec,
};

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

pub async fn leases(account: &str, count: usize) -> TestResult<Vec<WorkLease>> {
    let directory = tempfile::tempdir()?;
    let (registry, _) = catalog::registry(1, None)?;
    let store = BinaryStore::create(&directory.path().join("leases.db"), registry).await?;
    let works = (0..count)
        .map(|index| work(account, index))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let sweep = SweepId::new(format!("writer-{account}"))?;
    let mut leases = Vec::with_capacity(count);
    for _ in 0..count {
        leases.push(
            store
                .claim(&sweep, 100, 60_000)
                .await?
                .ok_or("fixture lease missing")?,
        );
    }
    drop(store);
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
