use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{
    DatabaseUrl, InventoryStore, PgStore, PgWriteConfig, SchemaRegistry,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::path::Path;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub struct StoreFixture {
    pub store: PgStore,
    pub database: TestDatabase,
}

impl StoreFixture {
    pub async fn create(catalog_path: &Path) -> TestResult<Self> {
        let catalog_bytes = std::fs::read(catalog_path)?;
        let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
        let registry = SchemaRegistry::new(&catalog_bytes, catalog.schemas().to_vec())?;
        let database = TestDatabase::create(&admin_url()?).await?;
        let url = DatabaseUrl::parse(database.url())?;
        let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
        Ok(Self { store, database })
    }

    pub async fn open(catalog_path: &Path, database_url: &str) -> TestResult<PgStore> {
        let catalog_bytes = std::fs::read(catalog_path)?;
        let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
        let registry = SchemaRegistry::new(&catalog_bytes, catalog.schemas().to_vec())?;
        let url = DatabaseUrl::parse(database_url)?;
        let store = PgStore::open(&url, PgWriteConfig::default()).await?;
        Ok(store)
    }

    pub async fn finish(mut self) -> TestResult {
        self.store.close().await;
        self.database.finish().await?;
        Ok(())
    }
}

impl std::ops::Deref for StoreFixture {
    type Target = PgStore;

    fn deref(&self) -> &Self::Target {
        &self.store
    }
}

impl std::ops::DerefMut for StoreFixture {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.store
    }
}