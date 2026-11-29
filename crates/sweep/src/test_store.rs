use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry};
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

pub(crate) async fn open(database: &TestDatabase) -> TestResult<PgStore> {
    Ok(PgStore::open(
        &DatabaseUrl::parse(database.url())?,
        PgWriteConfig::default(),
    )
    .await?)
}

pub(crate) async fn open_with_catalog(
    database: &TestDatabase,
    catalog: &[u8],
) -> TestResult<PgStore> {
    let store = PgStore::open(
        &DatabaseUrl::parse(database.url())?,
        PgWriteConfig::default(),
    )
    .await?;
    store.validate_catalog(catalog).await?;
    Ok(store)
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
