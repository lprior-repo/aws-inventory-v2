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

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, StoreError, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::{PgPool, Postgres, Transaction};
use std::time::Duration;

const OLD_INDEX: &str = "CREATE INDEX work_queue_pending_scope \
    ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";
const SCHEMA_LOCK: &str =
    "SELECT pg_advisory_xact_lock(hashtextextended('inventory.schema_init',0))";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn fresh_schema_installs_the_ordered_and_legacy_pending_indexes() -> TestResult {
    with_database(check_fresh).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn concurrent_opens_upgrade_the_legacy_index_without_changing_work() -> TestResult {
    with_database(upgrade).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn reopened_store_does_not_rebuild_the_index_or_acquire_the_schema_lock() -> TestResult {
    with_database(check_fast_reopen).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn legacy_migration_does_not_wait_for_read_transactions() -> TestResult {
    with_database(check_read_transaction).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dispersed_upgrade_does_not_queue_behind_active_writers() -> TestResult {
    with_database(check_write_transaction).await
}

async fn check_write_transaction(url: &str, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    sqlx::query("DROP INDEX inventory.work_queue_pending_dispersed")
        .execute(pool)
        .await?;
    let mut writer = pool.begin().await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=11 WHERE state=0")
        .execute(&mut *writer)
        .await?;
    let opened = tokio::time::timeout(
        Duration::from_secs(3),
        catalog_store::open_store(url, PgWriteConfig::default()),
    )
    .await;
    let result = match opened {
        Ok(Err(error)) => match error.downcast_ref::<StoreError>() {
            Some(StoreError::Postgres(sqlx::Error::Database(database_error))) => {
                database_error.code().as_deref() == Some("55P03")
            }
            _ => false,
        },
        Ok(Ok(store)) => {
            store.close().await;
            false
        }
        Err(_) => false,
    };
    let unrelated = tokio::time::timeout(
        Duration::from_secs(3),
        sqlx::query("UPDATE inventory.work_queue SET lease_until=12 WHERE state=2").execute(pool),
    )
    .await;
    writer.rollback().await?;
    assert!(result, "a busy upgrade must return lock_not_available");
    assert_eq!(unrelated??.rows_affected(), 1);
    let resumed = catalog_store::open_store(url, PgWriteConfig::default()).await?;
    resumed.close().await;
    ordered_index(pool).await?;
    Ok(())
}

async fn with_database(check: impl AsyncFn(&str, &PgPool) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    store.close().await;
    let result = check(database.url(), &pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_fresh(_: &str, pool: &PgPool) -> TestResult {
    ordered_index(pool).await.map(|_| ())
}

async fn ordered_index(pool: &PgPool) -> TestResult<i64> {
    let (oid, definition, predicate): (i64, String, String) = sqlx::query_as(
        "SELECT indexrelid::oid::bigint,pg_get_indexdef(indexrelid),\
         pg_get_expr(indpred,indrelid) FROM pg_index \
         WHERE indexrelid='inventory.work_queue_pending_dispersed'::regclass",
    )
    .fetch_one(pool)
    .await?;
    assert!(definition.contains(
        "(sweep_id, last_complete, early_start DESC, ((md5(scope_key))::uuid), scope_key)"
    ));
    assert_eq!(predicate, "(state <> 2)");
    let legacy_kept: bool = sqlx::query_scalar(
        "SELECT to_regclass('inventory.work_queue_pending_scope') IS NOT NULL \
            AND to_regclass('inventory.work_queue_pending_order') IS NOT NULL",
    )
    .fetch_one(pool)
    .await?;
    assert!(legacy_kept, "rollback window needs the legacy index");
    Ok(oid)
}

async fn upgrade(url: &str, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    let before = snapshot(pool).await?;
    install_legacy(pool).await?;
    let mut blocker = pool.begin().await?;
    sqlx::query(SCHEMA_LOCK).execute(&mut *blocker).await?;
    let (left, right, released) = tokio::join!(
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default()),
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default()),
        release_after_both_wait(pool, blocker),
    );
    let resolved_left = left?;
    let resolved_right = right?;
    resolved_left.close().await;
    resolved_right.close().await;
    released?;
    ordered_index(pool).await?;
    assert_eq!(snapshot(pool).await?, before);
    check_fast_reopen(url, pool).await?;
    let store =
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default())
            .await?;
    let claimed = store
        .claim_batch(&SweepId::new("upgrade".to_owned())?, 1000, 1000, 10)
        .await;
    store.close().await;
    let resolved_claimed = claimed?;
    assert_eq!(
        resolved_claimed.len(),
        2,
        "live, complete, or unknown work claimed"
    );
    assert!(resolved_claimed.iter().all(|lease| lease.generation() == 1));
    Ok(())
}

async fn install_legacy(pool: &PgPool) -> TestResult {
    let mut tx = pool.begin().await?;
    sqlx::query("DROP INDEX inventory.work_queue_pending_dispersed")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DROP INDEX inventory.work_queue_pending_order")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DROP INDEX IF EXISTS inventory.work_queue_pending_scope")
        .execute(&mut *tx)
        .await?;
    sqlx::query(OLD_INDEX).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn check_read_transaction(url: &str, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    install_legacy(pool).await?;
    let mut reader = pool.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
        .fetch_one(&mut *reader)
        .await?;
    assert_eq!(count, 5);
    let opened = tokio::time::timeout(
        Duration::from_secs(10),
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default()),
    )
    .await;
    reader.rollback().await?;
    opened??.close().await;
    ordered_index(pool).await?;
    Ok(())
}

async fn release_after_both_wait(pool: &PgPool, blocker: Transaction<'_, Postgres>) -> TestResult {
    let waited = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let waiters: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE locktype='advisory' AND NOT granted \
                 AND database=(SELECT oid FROM pg_database WHERE datname=current_database())",
            )
            .fetch_one(pool)
            .await?;
            if waiters >= 2 {
                return Ok::<_, sqlx::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    blocker.rollback().await?;
    waited??;
    Ok(())
}

async fn check_fast_reopen(url: &str, pool: &PgPool) -> TestResult {
    let before = ordered_index(pool).await?;
    let mut blocker = pool.begin().await?;
    sqlx::query(SCHEMA_LOCK).execute(&mut *blocker).await?;
    let reopened = tokio::time::timeout(
        Duration::from_secs(5),
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default()),
    )
    .await;
    blocker.rollback().await?;
    reopened??.close().await;
    assert_eq!(ordered_index(pool).await?, before);
    Ok(())
}

async fn seed(url: &str, pool: &PgPool) -> TestResult {
    let works = (1..=5).map(work).collect::<TestResult<Vec<_>>>()?;
    let store =
        crate::postgres_claim_index::catalog_store::open_store(url, PgWriteConfig::default())
            .await?;
    let seeded = store.seed_works(&works).await;
    store.close().await;
    seeded?;
    sqlx::query(
        "WITH ordered AS (SELECT scope_key,row_number() OVER(ORDER BY scope_key) AS n \
         FROM inventory.work_queue) UPDATE inventory.work_queue w SET \
         state=CASE o.n WHEN 1 THEN 0 WHEN 2 THEN 1 WHEN 3 THEN 1 WHEN 4 THEN 2 ELSE 3 END,\
         lease_until=CASE o.n WHEN 2 THEN 10 WHEN 3 THEN 9223372036854775807 ELSE 0 END,\
         last_complete=o.n%2 FROM ordered o WHERE w.scope_key=o.scope_key",
    )
    .execute(pool)
    .await?;
    Ok(())
}

type QueueRow = (Vec<u8>, i64, i64, i64, i64);

async fn snapshot(pool: &PgPool) -> TestResult<Vec<QueueRow>> {
    Ok(sqlx::query_as(
        "SELECT scope_key,state,generation,lease_until,last_complete \
         FROM inventory.work_queue ORDER BY scope_key",
    )
    .fetch_all(pool)
    .await?)
}

fn work(index: u32) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(&format!("us-east-{index}"))?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    Ok(WorkSpec::new(
        SweepId::new("upgrade".to_owned())?,
        scope,
        None,
        Vec::new(),
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn upgrading_the_original_queue_preserves_pending_and_leased_work() -> TestResult {
    with_database(upgrade_priority).await
}

async fn upgrade_priority(url: &str, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    let before = snapshot(pool).await?;
    sqlx::raw_sql(
        "ALTER TABLE inventory.work_queue DROP COLUMN early_start;
         CREATE INDEX work_queue_pending_dispersed ON inventory.work_queue
         (sweep_id,last_complete,(md5(scope_key)::uuid),scope_key) WHERE state<>2",
    )
    .execute(pool)
    .await?;
    let upgraded = catalog_store::open_store(url, PgWriteConfig::default()).await?;
    upgraded.close().await;
    ordered_index(pool).await?;
    assert_eq!(snapshot(pool).await?, before);
    let flagged: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE early_start")
            .fetch_one(pool)
            .await?;
    assert_eq!(flagged, 0);
    Ok(())
}
