use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::ResourceKey};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, ProjectionEdgeCursor, ProjectionEdgePage,
    ProjectionResource, ProjectionSnapshotRead, ProjectionStore, SchemaRegistry, StoreError,
    SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{PgPool, postgres::PgPoolOptions};

pub(crate) type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(crate) async fn create(registry: SchemaRegistry) -> TestResult<(TestDatabase, PgStore)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    Ok((database, store))
}

/// Seed `works` under a complete full-selection sweep plan whose roots are
/// exactly the seeded scopes, so completed sweeps may retire missing resources.
pub(crate) async fn seed_planned(store: &PgStore, works: &[WorkSpec]) -> TestResult<()> {
    let first = works
        .first()
        .ok_or("planned seed needs at least one work")?;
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
        works.iter().map(WorkSpec::scope),
    )?;
    store
        .create_sweep_manifest_with_plan(first.sweep(), &account, &plan)
        .await?;
    store.seed_works(works).await?;
    Ok(())
}

/// Seed one planned `ListPortals` root next to `works` and run its listing so every
/// work is an admitted child of that stable root, as a production sweep admits them.
pub(crate) async fn seed_under_root(store: &PgStore, works: Vec<WorkSpec>) -> TestResult<()> {
    use inventory_core::inventory::{OperationId, ScopeKey, ServiceId};
    use inventory_core::record::{Record, Value};
    let first = works.first().ok_or("rooted seed needs at least one work")?;
    let sweep = first.sweep().clone();
    let root = ScopeKey::new(
        first.scope().account().clone(),
        first.scope().region().clone(),
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    let empty = Record::encode(&Value::Map(std::collections::BTreeMap::new()))?;
    seed_planned(
        store,
        &[WorkSpec::new(
            sweep.clone(),
            root,
            None,
            empty.into_bytes(),
        )?],
    )
    .await?;
    let lease = store
        .claim(&sweep, 0, 10_000)
        .await?
        .ok_or("rooted listing absent")?;
    store
        .commit_page(inventory_engine::inventory::PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: works,
            done: true,
            observed_at_ms: 0,
        })
        .await?;
    Ok(())
}

/// Method-call spelling of [`seed_planned`] for fixtures that seed one sweep.
pub(crate) trait PlannedSeed {
    async fn seed_planned(&self, works: &[WorkSpec]) -> TestResult<()>;
}

impl PlannedSeed for PgStore {
    async fn seed_planned(&self, works: &[WorkSpec]) -> TestResult<()> {
        seed_planned(self, works).await
    }
}

pub(crate) async fn open(database: &TestDatabase) -> TestResult<PgStore> {
    let pool = PgPool::connect(database.url()).await?;
    let bytes = sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'",
    )
    .fetch_one(&pool)
    .await?;
    pool.close().await;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    Ok(PgStore::open(
        &DatabaseUrl::parse(database.url())?,
        PgWriteConfig::default(),
        &catalog,
    )
    .await?)
}

pub(crate) async fn open_with_catalog(
    database: &TestDatabase,
    catalog_bytes: &[u8],
) -> TestResult<PgStore> {
    let catalog = RuntimeCatalog::from_bytes(catalog_bytes)?;
    Ok(PgStore::open(
        &DatabaseUrl::parse(database.url())?,
        PgWriteConfig::default(),
        &catalog,
    )
    .await?)
}

pub(crate) async fn reader(database: &TestDatabase) -> TestResult<PgPool> {
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET search_path = inventory")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(database.url())
        .await?)
}

pub(crate) async fn projection_resources(
    store: &PgStore,
    after: Option<ResourceKey>,
    limit: u16,
) -> Result<Vec<ProjectionResource>, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resources = snapshot.resources(after, limit).await?;
    snapshot.finish().await?;
    Ok(resources)
}

pub(crate) async fn projection_resource(
    store: &PgStore,
    key: &ResourceKey,
) -> Result<Option<ProjectionResource>, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let resource = snapshot.resource(key).await?;
    snapshot.finish().await?;
    Ok(resource)
}

pub(crate) async fn projection_edges(
    store: &PgStore,
    after: Option<ProjectionEdgeCursor>,
    limit: u16,
) -> Result<ProjectionEdgePage, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let edges = snapshot.edges(after, limit).await?;
    snapshot.finish().await?;
    Ok(edges)
}

pub(crate) async fn projection_edges_for(
    store: &PgStore,
    key: &ResourceKey,
    after: Option<ProjectionEdgeCursor>,
    limit: u16,
) -> Result<ProjectionEdgePage, StoreError> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let edges = snapshot.edges_for(key, after, limit).await?;
    snapshot.finish().await?;
    Ok(edges)
}

/// Simulate the server deadline passing for a fixture with one in-flight
/// scope. The claim API uses PostgreSQL time, independent of caller time.
pub(crate) async fn expire_single_lease(
    pool: &PgPool,
    sweep: &inventory_engine::inventory::SweepId,
    generation: i64,
    token: Option<&[u8]>,
) -> TestResult<()> {
    let expired = sqlx::query(
        "UPDATE work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1 \
         AND generation=$2 AND token IS NOT DISTINCT FROM $3 AND lease_until>0",
    )
    .bind(sweep.as_str())
    .bind(generation)
    .bind(token)
    .execute(pool)
    .await?;
    assert_eq!(expired.rows_affected(), 1, "expected one leased scope");
    Ok(())
}
