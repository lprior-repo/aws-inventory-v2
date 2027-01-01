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

mod postgres_support;

use inventory_core::{
    catalog::runtime::{RuntimeCatalog, RuntimeCatalogError},
    inventory::{Column, InventoryError, KindSchema, ScalarType},
};
use inventory_engine::inventory::{SchemaRegistry, StoreError, postgres::schema};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::{PgPool, Row};
use std::{sync::Arc, time::Instant};

#[test]
fn registry_accepts_reordered_schemas_and_rejects_changed_columns() -> TestResult {
    let (expected, bytes) = registry(12, None)?;
    let mut schemas = expected.schemas().to_vec();
    schemas.reverse();
    assert_registry(&SchemaRegistry::new(&bytes, schemas.clone())?, &expected);

    let first = schemas.first_mut().ok_or("missing fixture schema")?;
    let columns = first
        .columns()
        .iter()
        .map(|column| Column::new(column.path().to_vec(), ScalarType::Text))
        .collect::<Result<_, _>>()?;
    *first = Arc::new(KindSchema::new(
        first.kind().clone(),
        first.table().clone(),
        columns,
    )?);
    match SchemaRegistry::new(&bytes, schemas) {
        Err(StoreError::Invalid("kind schemas differ from checked runtime catalog")) => Ok(()),
        Err(error) => Err(error.into()),
        Ok(_) => Err("changed columns passed catalog validation".into()),
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_501_kinds_when_initialized_then_registry_and_500_table_batches_round_trip()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let result = check_schema(&pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_schema(pool: &PgPool) -> TestResult {
    let (registry, bytes) = registry(501, None)?;
    let local_catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let started = Instant::now();
    schema::initialize(pool, &registry).await?;
    let create_ms = started.elapsed().as_millis();
    let next_started = Instant::now();
    let loaded = schema::load_registry(pool, &local_catalog).await?;
    let reopen_ms = next_started.elapsed().as_millis();
    assert_registry(&loaded, &registry);
    let groups: Vec<i64> = sqlx::query_scalar("SELECT count(*) FROM pg_class WHERE relnamespace='inventory'::regnamespace AND relkind='r' AND relname ~ '^kind_[0-9]+$' GROUP BY xmin::text ORDER BY count(*)")
        .fetch_all(pool)
        .await?;
    assert_eq!(groups, [1, 500]);
    assert!(schema::initialize(pool, &registry).await.is_err());
    record_budget(pool, create_ms, reopen_ms).await?;
    round_trip_scalars(pool).await?;
    verify_reviewed_catalog_guard(pool, &bytes, &local_catalog).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_identifier_boundaries_when_initialized_then_63_is_preserved_and_64_refused()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let result = check_identifier_boundaries(&pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_identifier_boundaries(pool: &PgPool) -> TestResult {
    let name = "t".repeat(63);
    let (valid, _) = registry(1, Some(&name))?;
    schema::initialize(pool, &valid).await?;
    let actual: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds")
        .fetch_one(pool)
        .await?;
    assert_eq!(actual, name);
    let refused = registry(1, Some(&"t".repeat(64)))
        .err()
        .ok_or("64-byte table name was accepted")?;
    assert!(matches!(
        refused.downcast_ref::<RuntimeCatalogError>(),
        Some(RuntimeCatalogError::Inventory(InventoryError::SqlName))
    ));
    Ok(())
}

async fn record_budget(pool: &PgPool, create_ms: u128, reopen_ms: u128) -> TestResult {
    let row = sqlx::query("SELECT (SELECT count(*) FROM information_schema.tables WHERE table_schema='inventory') AS tables,(SELECT count(*) FROM information_schema.columns WHERE table_schema='inventory') AS columns,pg_database_size(current_database()) AS bytes")
        .fetch_one(pool).await?;
    let tables: i64 = row.try_get("tables")?;
    let columns: i64 = row.try_get("columns")?;
    let bytes: i64 = row.try_get("bytes")?;
    println!(
        "P11 synthetic_kinds=501 create_ms={create_ms} reopen_ms={reopen_ms} tables={tables} columns={columns} empty_database_bytes={bytes}"
    );
    Ok(())
}

fn assert_registry(loaded: &SchemaRegistry, expected: &SchemaRegistry) {
    assert_eq!(loaded.digest(), expected.digest());
    assert_eq!(loaded.schemas(), expected.schemas());
}

async fn round_trip_scalars(pool: &PgPool) -> TestResult {
    sqlx::query("INSERT INTO inventory.kind_0(account,region,id,content_hash,first_seen,last_changed,record,f_1,f_2,f_3,f_4,f_5,f_6) VALUES('a','r','i',$1,1,2,$1,true,$2,'NaN'::float8,'text',$3,timestamptz '2000-01-01 00:00:00+00' + (123456789::bigint / 1000) * interval '1 microsecond')")
        .bind(vec![1_u8]).bind(i64::MIN).bind(vec![7_u8; 1_048_576]).execute(pool).await?;
    let row = sqlx::query("SELECT f_1,f_2,f_3,f_4,f_5,to_char(f_6 AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS.US') AS time FROM inventory.kind_0")
        .fetch_one(pool).await?;
    assert!(row.try_get::<bool, _>("f_1")?);
    assert_eq!(row.try_get::<i64, _>("f_2")?, i64::MIN);
    assert!(row.try_get::<f64, _>("f_3")?.is_nan());
    assert_eq!(row.try_get::<String, _>("f_4")?, "text");
    assert_eq!(row.try_get::<Vec<u8>, _>("f_5")?, vec![7_u8; 1_048_576]);
    assert_eq!(
        row.try_get::<String, _>("time")?,
        "2000-01-01 00:00:00.123456"
    );
    Ok(())
}

async fn verify_reviewed_catalog_guard(
    pool: &PgPool,
    catalog_bytes: &[u8],
    local_catalog: &RuntimeCatalog<'_>,
) -> TestResult {
    sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
        .execute(pool)
        .await?;
    assert!(matches!(
        schema::load_registry(pool, local_catalog).await,
        Err(inventory_engine::inventory::StoreError::CatalogMismatch)
    ));
    restore_reviewed_catalog(pool, catalog_bytes).await?;

    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='reviewed_catalog'")
        .bind(b"damaged catalog".as_slice())
        .execute(pool)
        .await?;
    assert!(matches!(
        schema::load_registry(pool, local_catalog).await,
        Err(inventory_engine::inventory::StoreError::CatalogMismatch)
    ));
    restore_reviewed_catalog(pool, catalog_bytes).await?;

    let oversized_size = inventory_core::catalog::MAX_CATALOG_BYTES
        .checked_add(1)
        .ok_or("catalog bound overflow")?;
    let oversized = vec![0_u8; oversized_size];
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='reviewed_catalog'")
        .bind(oversized)
        .execute(pool)
        .await?;
    assert!(matches!(
        schema::load_registry(pool, local_catalog).await,
        Err(inventory_engine::inventory::StoreError::CatalogMismatch)
    ));
    restore_reviewed_catalog(pool, catalog_bytes).await?;
    Ok(())
}

async fn restore_reviewed_catalog(pool: &PgPool, catalog: &[u8]) -> TestResult {
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='reviewed_catalog'")
        .bind(catalog)
        .execute(pool)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn blocked_lane_allows_partial_ddl_then_two_installers_resume_after_cancellation()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    let result = check_lane_resume(&pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_lane_resume(pool: &PgPool) -> TestResult {
    use std::time::Duration;
    let (registry, bytes) = registry(1_501, None)?;
    let mut blocker = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('inventory.schema_kind_lane'), $1)")
        .bind(0_i32)
        .execute(&mut *blocker)
        .await?;

    tokio::select! {
        finished = schema::initialize(pool, &registry) => {
            finished?;
            return Err("initializer published with lane zero locked".into());
        }
        partial = tokio::time::timeout(Duration::from_secs(30), wait_for_partial_batch(pool)) => partial??,
    }
    blocker.rollback().await?;
    tokio::time::timeout(Duration::from_secs(60), async {
        tokio::try_join!(
            schema::initialize(pool, &registry),
            schema::initialize(pool, &registry)
        )
    })
    .await??;
    assert_eq!(schema::state(pool).await?, schema::SchemaState::Ready);
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    assert_registry(&schema::load_registry(pool, &catalog).await?, &registry);
    let groups = physical_batch_sizes(pool).await?;
    assert_eq!(
        groups,
        [
            1, 125, 125, 125, 125, 125, 125, 125, 125, 125, 125, 125, 125
        ]
    );
    Ok(())
}

async fn wait_for_partial_batch(pool: &PgPool) -> TestResult {
    loop {
        match schema::state(pool).await? {
            schema::SchemaState::Absent => {}
            schema::SchemaState::Ready => {
                return Err("published before all batches committed".into());
            }
            schema::SchemaState::Incomplete => {
                let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.kind_schemas")
                    .fetch_one(pool)
                    .await?;
                if count > 0 {
                    assert!(count < 1_501);
                    assert_eq!(schema::state(pool).await?, schema::SchemaState::Incomplete);
                    return Ok(());
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

async fn physical_batch_sizes(pool: &PgPool) -> TestResult<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM inventory.kind_schemas s JOIN pg_class c \
         ON c.relname=s.table_name AND c.relnamespace='inventory'::regnamespace \
         AND c.relkind='r' AND c.xmin=s.xmin GROUP BY c.xmin::text ORDER BY count(*)",
    )
    .fetch_all(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn large_registry_with_one_connection_retains_serial_batches() -> TestResult {
    let (registry, _) = registry(1_501, None)?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    let result = schema::initialize(&pool, &registry).await;
    let groups = physical_batch_sizes(&pool).await;
    pool.close().await;
    database.finish().await?;
    result?;
    let sizes = groups?;
    if sizes != [1, 500, 500, 500] {
        return Err(format!("unexpected single-connection transaction sizes {sizes:?}").into());
    }
    Ok(())
}
