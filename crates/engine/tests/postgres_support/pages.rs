use super::{TestResult, registry};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SweepId, SweepPartition, SweepPlan,
    SweepSelection, SweepSelectionMode, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::BTreeMap;

pub async fn run(check: impl AsyncFn(&PgStore, &PgPool, &str) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = check(&store, &pool, database.url()).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

pub fn key(id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse(id)?,
    })
}

pub fn work(sweep: &str, parent: Option<ResourceKey>) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        parent,
    )?;
    Ok(WorkSpec::new(
        SweepId::new(sweep.to_owned())?,
        scope,
        None,
        Vec::new(),
    )?)
}

/// Create the sweep manifest with a complete full-selection plan rooted at
/// exactly `roots`; only such sweeps may count authoritative misses.
pub async fn create_planned_manifest(store: &PgStore, roots: &[WorkSpec]) -> TestResult<SweepId> {
    let first = roots.first().ok_or("planned manifest needs a root")?;
    let account = first.scope().account().clone();
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(
        selection,
        *store.registry().digest(),
        roots.iter().map(WorkSpec::scope),
    )?;
    store
        .create_sweep_manifest_with_plan(first.sweep(), &account, &plan)
        .await?;
    Ok(first.sweep().clone())
}

pub async fn claim(store: &PgStore, sweep: &str, at: i64) -> TestResult<WorkLease> {
    Ok(store
        .claim(&SweepId::new(sweep.to_owned())?, at, 10_000)
        .await?
        .ok_or("missing lease")?)
}

pub async fn seed(store: &PgStore, sweep: &str) -> TestResult<WorkLease> {
    store.seed_works(&[work(sweep, None)?]).await?;
    claim(store, sweep, 1).await
}

/// Seed through a complete full-selection plan rooted at the fixture's work so
/// terminal misses can count as authoritative retirement evidence.
pub async fn planned_seed(store: &PgStore, sweep: &str) -> TestResult<WorkLease> {
    let root = work(sweep, None)?;
    create_planned_manifest(store, std::slice::from_ref(&root)).await?;
    store.seed_works(std::slice::from_ref(&root)).await?;
    claim(store, sweep, 1).await
}

pub fn observation(
    id: &str,
    fields: impl IntoIterator<Item = (u32, Value)>,
    masks: Exclusions,
) -> TestResult<Observation> {
    let mut fields = fields
        .into_iter()
        .map(|(id, value)| Ok((Key::Field(FieldId::new(id)?), value)))
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    fields.insert(Key::Field(FieldId::new(4)?), Value::Text(id.to_owned()));
    Ok(Observation::new(
        key(id)?,
        Record::encode(&Value::Map(fields))?,
        &masks,
        None,
    )?)
}

pub fn page(lease: WorkLease, observations: Vec<Observation>, token: u8, at: i64) -> PageCommit {
    PageCommit {
        next_token: Some(vec![token]),
        continuation_digest: Some(Sha256::digest([token]).into()),
        done: false,
        ..terminal_page(lease, observations, at)
    }
}

pub fn terminal_page(lease: WorkLease, observations: Vec<Observation>, at: i64) -> PageCommit {
    PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: at,
    }
}
