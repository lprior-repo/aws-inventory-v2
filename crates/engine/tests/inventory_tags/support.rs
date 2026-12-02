pub(super) use super::fixture_source::{TestResult, observation, page, resource};
use super::fixture_source::{catalog_bytes, scope};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{OperationId, ResourceKey, ScopeKey, ServiceId},
    record::{Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};

pub(super) async fn fixture() -> TestResult<(TestDatabase, PgStore)> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let bytes = catalog_bytes()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let store = PgStore::create(
        &url,
        SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?,
        PgWriteConfig::default(),
    )
    .await?;
    Ok((database, store))
}

pub(super) async fn reopen(database: &TestDatabase) -> TestResult<PgStore> {
    let url = DatabaseUrl::parse(database.url())?;
    Ok(crate::inventory_tags::catalog_store::open_store(&url, PgWriteConfig::default()).await?)
}

pub(super) fn work(sweep: &str, region: &str) -> TestResult<WorkSpec> {
    work_for(sweep, scope(region)?)
}

pub(super) fn child_work(sweep: &str, parent: &ResourceKey) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        parent.account.clone(),
        parent.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse("ListThings")?,
        Some(parent.clone()),
    )?;
    work_for(sweep, scope)
}

fn work_for(sweep: &str, scope: ScopeKey) -> TestResult<WorkSpec> {
    let sweep = SweepId::new(sweep.to_owned())?;
    let bindings = Record::encode(&Value::Map(Default::default()))?.into_bytes();
    Ok(WorkSpec::new(sweep, scope, None, bindings)?)
}
