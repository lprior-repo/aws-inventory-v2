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
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, StoreError};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::{PgPool, query_scalar};
use std::time::Duration;

#[test]
fn given_catalog_sizes_when_building_fixtures_then_kind_counts_match() -> TestResult {
    for count in [1, 100, 500, 1_000, 5_000] {
        let (catalog, _) = registry(count, None)?;
        if catalog.schemas().len() != usize::try_from(count)? {
            return Err(format!("expected {count} catalog kinds").into());
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_interrupted_batch_when_created_again_then_initialization_resumes() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let result = check(&pool, database.url()).await;
    pool.close().await;
    database.finish().await?;
    result
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_concurrent_creators_when_database_is_empty_then_both_finish_ready() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = registry(1, None)?;
    let url = DatabaseUrl::parse(database.url())?;
    let config = PgWriteConfig::default();
    let blocker = PgPool::connect(database.url()).await?;
    let mut lock_connection = blocker.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock(hashtextextended('inventory.schema_init',0))")
        .execute(&mut *lock_connection)
        .await?;
    let left_url = url.clone();
    let right_url = url.clone();
    let left_registry = registry.clone();
    let left = tokio::spawn(async move { PgStore::create(&left_url, left_registry, config).await });
    let right = tokio::spawn(async move { PgStore::create(&right_url, registry, config).await });
    wait_for_schema_lock_waiters(&blocker).await?;
    let released: bool =
        query_scalar("SELECT pg_advisory_unlock(hashtextextended('inventory.schema_init',0))")
            .fetch_one(&mut *lock_connection)
            .await?;
    if !released {
        return Err("schema initialization lock was not held".into());
    }
    drop(lock_connection);
    blocker.close().await;
    let (inner_left, inner_right) = tokio::join!(left, right,);
    let resolved_left = inner_left??;
    let resolved_right = inner_right??;
    let pool = PgPool::connect(database.url()).await?;
    let ready: bool =
        query_scalar("SELECT EXISTS(SELECT 1 FROM inventory.metadata WHERE key='schema_version')")
            .fetch_one(&pool)
            .await?;
    if !ready {
        return Err("concurrent creation did not publish readiness".into());
    }
    pool.close().await;
    resolved_left.close().await;
    resolved_right.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn given_5000_kinds_when_initialized_then_batch_sql_counts_are_bounded() -> TestResult {
    check_batch_sql_counts(PgWriteConfig::default(), 40, 80).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn given_5000_kinds_when_serial_then_original_sql_budget_is_preserved() -> TestResult {
    check_batch_sql_counts(PgWriteConfig::new(1)?, 10, 10).await
}

async fn check_batch_sql_counts(
    config: PgWriteConfig,
    batches: i64,
    batch_locks: i64,
) -> TestResult {
    const SCHEMA_LOCKS: i64 = 4;
    const EXTENSION_TABLE_LOCKS: i64 = 2;
    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = registry(5_000, None)?;
    let pool = PgPool::connect(database.url()).await?;
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
        .execute(&pool)
        .await?;
    let before = kind_sql_counts(&pool).await?;
    let url = DatabaseUrl::parse(database.url())?;
    PgStore::create(&url, registry, config).await?.close().await;
    let after = kind_sql_counts(&pool).await?;
    for (label, actual, expected) in [
        (
            "state reads",
            after.state_checks.checked_sub(before.state_checks),
            2,
        ),
        (
            "presence checks",
            after.presence_checks.checked_sub(before.presence_checks),
            batches,
        ),
        (
            "locks",
            after.advisory_locks.checked_sub(before.advisory_locks),
            batch_locks + SCHEMA_LOCKS + EXTENSION_TABLE_LOCKS,
        ),
        (
            "tables",
            after.created_tables.checked_sub(before.created_tables),
            5_000,
        ),
    ] {
        if actual != Some(expected) {
            return Err(format!("expected {expected} {label}, observed {actual:?}").into());
        }
    }
    let stored: i64 = query_scalar("SELECT count(*) FROM inventory.kind_schemas")
        .fetch_one(&pool)
        .await?;
    if stored != 5_000 {
        return Err(format!("expected 5000 kinds, got {stored}").into());
    }
    let tables: i64 = query_scalar(
        "SELECT count(*) FROM inventory.kind_schemas AS schemas \
         JOIN pg_class AS relations ON relations.relname=schemas.table_name \
           AND relations.relnamespace='inventory'::regnamespace \
         WHERE relations.relkind='r'",
    )
    .fetch_one(&pool)
    .await?;
    if tables != 5_000 {
        return Err(format!("expected 5000 tables, got {tables}").into());
    }
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[derive(Default)]
struct KindSqlCounts {
    state_checks: i64,
    presence_checks: i64,
    advisory_locks: i64,
    created_tables: i64,
}

async fn kind_sql_counts(pool: &PgPool) -> TestResult<KindSqlCounts> {
    Ok(KindSqlCounts {
        state_checks: query_calls(
            pool,
            "SELECT EXISTS(SELECT % FROM pg_namespace%AS namespace%AS metadata",
        )
        .await?,
        presence_checks: query_calls(pool, "SELECT kind FROM inventory.kind_schemas%").await?,
        advisory_locks: query_calls(pool, "%pg_advisory_xact_lock%").await?,
        created_tables: query_calls_regex(pool, r#"^CREATE TABLE inventory\."kind_[0-9]+"#).await?,
    })
}

async fn query_calls(pool: &PgPool, pattern: &str) -> Result<i64, sqlx::Error> {
    query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements \
         WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) \
           AND query LIKE $1",
    )
    .bind(pattern)
    .fetch_one(pool)
    .await
}

async fn query_calls_regex(pool: &PgPool, pattern: &str) -> Result<i64, sqlx::Error> {
    query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements \
         WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) \
           AND query ~ $1",
    )
    .bind(pattern)
    .fetch_one(pool)
    .await
}

async fn wait_for_schema_lock_waiters(pool: &PgPool) -> TestResult {
    let waiters: i64 = query_scalar(
        "SELECT count(*) FROM pg_stat_activity \
         WHERE datname=current_database() AND wait_event_type='Lock' \
           AND query LIKE '%pg_advisory_xact_lock%' \
           AND query LIKE '%inventory.schema_init%'",
    )
    .fetch_one(pool)
    .await?;
    if waiters >= 2 {
        return Ok(());
    }
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let next_waiters: i64 = query_scalar(
                "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname=current_database() AND wait_event_type='Lock' \
                   AND query LIKE '%pg_advisory_xact_lock%' \
                   AND query LIKE '%inventory.schema_init%'",
            )
            .fetch_one(pool)
            .await?;
            if next_waiters >= 2 {
                return Ok::<(), sqlx::Error>(());
            }
            tokio::task::yield_now().await;
        }
    })
    .await??;
    Ok(())
}

async fn check(pool: &PgPool, url: &str) -> TestResult {
    let parsed = DatabaseUrl::parse(url)?;
    let config = PgWriteConfig::default();
    let (registry, bytes) = registry(501, None)?;
    let local_catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let Some(last) = registry.schemas().last() else {
        return Err("registry is empty".into());
    };
    let inner_last = format!("inventory.{}", last.table().as_str());
    sqlx::query("CREATE TABLE public.fail_target(name text NOT NULL)")
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO public.fail_target(name) VALUES($1)")
        .bind(inner_last)
        .execute(pool)
        .await?;
    sqlx::query("CREATE FUNCTION fail_last() RETURNS event_trigger LANGUAGE plpgsql AS $$ DECLARE r record; BEGIN FOR r IN SELECT * FROM pg_event_trigger_ddl_commands() LOOP IF r.object_identity IN (SELECT name FROM public.fail_target) THEN RAISE EXCEPTION 'injected interruption'; END IF; END LOOP; END $$")
        .execute(pool).await?;
    sqlx::query("CREATE EVENT TRIGGER fail_last ON ddl_command_end EXECUTE FUNCTION fail_last()")
        .execute(pool)
        .await?;

    let catalog = inventory_engine::inventory::CompleteCatalog::from_bytes(&bytes)?;
    let fresh = PgStore::probe(&parsed, config).await?;
    assert!(!fresh.is_ready());
    assert!(fresh.open_or_create(&catalog).await.is_err());

    assert!(
        PgStore::is_ready(&parsed, config, &local_catalog)
            .await?
            .is_none()
    );
    let open_result =
        crate::postgres_interrupted_init::catalog_store::open_store(url, config).await;
    assert!(matches!(
        open_result,
        Err(error) if error.downcast_ref::<StoreError>()
            .is_some_and(|item_error| matches!(item_error, StoreError::InitializationIncomplete))
    ));
    let created: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.kind_schemas")
        .fetch_one(pool)
        .await?;
    assert_eq!(created, 500);

    let (other, _) = registry_with_other_digest()?;
    assert!(matches!(
        PgStore::create(&parsed, other, config).await,
        Err(StoreError::CatalogMismatch)
    ));

    sqlx::query("DROP EVENT TRIGGER fail_last")
        .execute(pool)
        .await?;
    let interrupted = PgStore::probe(&parsed, config).await?;
    assert!(!interrupted.is_ready());
    interrupted.open_or_create(&catalog).await?.close().await;

    assert!(
        PgStore::is_ready(&parsed, config, &local_catalog)
            .await?
            .is_some()
    );
    let reopened = crate::postgres_interrupted_init::catalog_store::open_store(url, config).await?;
    assert_eq!(reopened.registry().schemas().len(), 501);
    reopened.close().await;
    let (resolved_registry, _) = self::registry(501, None)?;
    assert!(matches!(
        PgStore::create(&parsed, resolved_registry, config).await,
        Err(StoreError::Invalid("inventory schema already exists"))
    ));
    Ok(())
}

fn registry_with_other_digest() -> TestResult<(inventory_engine::inventory::SchemaRegistry, Vec<u8>)>
{
    registry(2, None)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn damaged_schema_cannot_publish_readiness() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = registry(1, None)?;
    let url = DatabaseUrl::parse(database.url())?;
    let config = PgWriteConfig::default();
    PgStore::create(&url, registry.clone(), config)
        .await?
        .close()
        .await;
    let pool = PgPool::connect(database.url()).await?;
    sqlx::query("DELETE FROM inventory.metadata WHERE key='schema_version'")
        .execute(&pool)
        .await?;
    sqlx::query("DROP TABLE inventory.kind_0")
        .execute(&pool)
        .await?;
    if !matches!(
        PgStore::create(&url, registry.clone(), config).await,
        Err(StoreError::Invalid("inventory kind table is missing"))
    ) {
        return Err("creation did not reject missing kind table".into());
    }
    let ready: bool =
        query_scalar("SELECT EXISTS(SELECT 1 FROM inventory.metadata WHERE key='schema_version')")
            .fetch_one(&pool)
            .await?;
    if ready {
        return Err("damaged schema was published".into());
    }
    sqlx::query("DELETE FROM inventory.metadata WHERE key='catalog_digest'")
        .execute(&pool)
        .await?;
    if !matches!(
        PgStore::create(&url, registry.clone(), config).await,
        Err(StoreError::Invalid(
            "incomplete inventory schema has no catalog digest"
        ))
    ) {
        return Err("creation did not reject missing digest".into());
    }
    sqlx::query("DROP TABLE inventory.metadata")
        .execute(&pool)
        .await?;
    if !matches!(
        PgStore::create(&url, registry, config).await,
        Err(StoreError::Invalid(
            "inventory schema exists without metadata"
        ))
    ) {
        return Err("creation did not reject missing metadata table".into());
    }
    pool.close().await;
    database.finish().await?;
    Ok(())
}
