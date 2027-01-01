#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
mod postgres_support;

use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::postgres::{DatabaseUrl, PgStore, PgWriteConfig};
use inventory_engine::inventory::{InventoryStore, StoreError};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;

#[test]
fn postgres_given_password_when_rendered_then_url_is_redacted() -> TestResult {
    let url = DatabaseUrl::parse("postgresql://user:s%40cret@localhost/inventory?password=hidden")?;
    assert_eq!(url.to_string(), "postgresql://***");
    assert!(!format!("{url:?}").contains("s%40cret"));
    assert!(!format!("{url:?}").contains("hidden"));
    let invalid = DatabaseUrl::parse("postgres://user:secret@localhost:invalid/db");
    assert!(invalid.is_err());
    assert!(!format!("{invalid:?}").contains("secret"));
    assert!(DatabaseUrl::parse("mysql://secret").is_err());
    assert!(DatabaseUrl::parse(&"p".repeat(8_193)).is_err());
    assert_eq!(PgWriteConfig::default().max_connections(), 8);
    assert!(PgWriteConfig::new(0).is_err());
    assert!(PgWriteConfig::new(65).is_err());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_catalog_when_created_then_reopens() -> TestResult {
    with_database(check_reopen).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_empty_database_when_opened_then_refused() -> TestResult {
    with_database(check_empty).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_wrong_version_when_opened_then_refused() -> TestResult {
    with_database(check_version).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_wrong_digest_when_opened_then_refused() -> TestResult {
    with_database(check_digest).await
}

async fn with_database(check: impl AsyncFn(&str, &PgPool) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let result = check(database.url(), &pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_reopen(url: &str, _: &PgPool) -> TestResult {
    let (registry, bytes) = registry(1, None)?;
    let expected = *registry.digest();
    let store = PgStore::create(
        &DatabaseUrl::parse(url)?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    store.validate_catalog(&bytes).await?;
    check_runtime_identity(&store, &bytes).await?;
    assert!(matches!(
        store.validate_catalog(b"wrong").await,
        Err(StoreError::CatalogMismatch)
    ));
    store.close().await;
    let reopened =
        crate::postgres_connection::catalog_store::open_store(url, PgWriteConfig::default())
            .await?;
    check_runtime_identity(&reopened, &bytes).await?;
    assert_eq!(*reopened.registry().digest(), expected);
    assert_eq!(reopened.config().max_connections(), 8);
    reopened.close().await;
    Ok(())
}

async fn check_runtime_identity(store: &impl InventoryStore, bytes: &[u8]) -> TestResult {
    let copied_bytes = bytes.to_vec();
    let catalog = RuntimeCatalog::from_bytes(&copied_bytes)?;
    store.validate_runtime_catalog(&catalog).await?;
    let selected = catalog.select_services(&["example:ListThings0".into()])?;
    store.validate_runtime_catalog(&selected).await?;
    let (_, wrong_bytes) = registry(1, Some("different_table"))?;
    let wrong_catalog = RuntimeCatalog::from_bytes(&wrong_bytes)?;
    for _ in 0..2 {
        assert!(matches!(
            store.validate_runtime_catalog(&wrong_catalog).await,
            Err(StoreError::CatalogMismatch)
        ));
    }
    store.validate_runtime_catalog(&selected).await?;
    Ok(())
}

async fn check_empty(url: &str, _: &PgPool) -> TestResult {
    assert!(
        crate::postgres_connection::catalog_store::open_store(url, PgWriteConfig::default())
            .await
            .is_err()
    );
    Ok(())
}

async fn create(url: &str) -> TestResult {
    let (registry, _) = registry(1, None)?;
    PgStore::create(
        &DatabaseUrl::parse(url)?,
        registry,
        PgWriteConfig::default(),
    )
    .await?
    .close()
    .await;
    Ok(())
}

async fn check_version(url: &str, pool: &PgPool) -> TestResult {
    create(url).await?;
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='schema_version'")
        .bind(b"99".as_slice())
        .execute(pool)
        .await?;
    let result =
        crate::postgres_connection::catalog_store::open_store(url, PgWriteConfig::default()).await;
    assert!(matches!(
        result,
        Err(error) if error.downcast_ref::<StoreError>()
            .is_some_and(|item_error| matches!(item_error, StoreError::SchemaVersion { found: 99 }))
    ));
    Ok(())
}

async fn check_digest(url: &str, pool: &PgPool) -> TestResult {
    create(url).await?;
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
        .bind(vec![0_u8; 32])
        .execute(pool)
        .await?;
    let result =
        crate::postgres_connection::catalog_store::open_store(url, PgWriteConfig::default()).await;
    assert!(matches!(
        result,
        Err(error) if error.downcast_ref::<StoreError>()
            .is_some_and(|item_error| matches!(item_error, StoreError::CatalogMismatch))
    ));
    Ok(())
}

#[tokio::test]
async fn postgres_given_connection_error_when_reported_then_password_is_absent() -> TestResult {
    let directory = tempfile::tempdir()?;
    let address = format!(
        "postgresql://user:secret@localhost/db?host={}",
        directory.path().display()
    );
    let error = match crate::postgres_connection::catalog_store::open_store(
        &address,
        PgWriteConfig::default(),
    )
    .await
    {
        Err(error) => error,
        Ok(store) => {
            store.close().await;
            return Err("unexpected PostgreSQL server".into());
        }
    };
    assert!(!error.to_string().contains("secret"));
    assert!(!format!("{error:?}").contains("secret"));
    Ok(())
}
