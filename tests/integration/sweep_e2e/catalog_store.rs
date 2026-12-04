use anyhow::Result;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig};
use sqlx::PgPool;

pub(super) async fn open_store(url: &str) -> Result<PgStore> {
    let pool = PgPool::connect(url).await?;
    let bytes = sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'",
    )
    .fetch_one(&pool)
    .await?;
    pool.close().await;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    Ok(PgStore::open(
        &DatabaseUrl::parse(url)?,
        PgWriteConfig::default(),
        &catalog,
    )
    .await?)
}
