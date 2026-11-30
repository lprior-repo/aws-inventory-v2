mod postgres_support;

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SweepId, WorkSpec};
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
async fn fresh_schema_installs_only_the_ordered_pending_index() -> TestResult {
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
async fn coexisting_legacy_index_is_removed_without_rebuilding_the_ordered_index() -> TestResult {
    with_database(check_coexisting).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn legacy_migration_waits_for_read_then_write_transactions_without_deadlock() -> TestResult {
    with_database(check_read_then_write).await
}

async fn with_database(check: impl AsyncFn(&DatabaseUrl, &PgPool) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    store.close().await;
    let result = check(&url, &pool).await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn check_fresh(_: &DatabaseUrl, pool: &PgPool) -> TestResult {
    ordered_index(pool).await.map(|_| ())
}

async fn ordered_index(pool: &PgPool) -> TestResult<i64> {
    let (oid, definition, predicate): (i64, String, String) = sqlx::query_as(
        "SELECT indexrelid::oid::bigint,pg_get_indexdef(indexrelid),\
         pg_get_expr(indpred,indrelid) FROM pg_index \
         WHERE indexrelid='inventory.work_queue_pending_order'::regclass",
    )
    .fetch_one(pool)
    .await?;
    assert!(definition.contains("(sweep_id, last_complete, scope_key)"));
    // Pending-work consumers deliberately retain unknown legacy states too.
    assert_eq!(predicate, "(state <> 2)");
    let old_absent: bool =
        sqlx::query_scalar("SELECT to_regclass('inventory.work_queue_pending_scope') IS NULL")
            .fetch_one(pool)
            .await?;
    assert!(old_absent, "legacy index still adds queue-write overhead");
    Ok(oid)
}

async fn upgrade(url: &DatabaseUrl, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    let before = snapshot(pool).await?;
    install_legacy(pool).await?;
    let mut blocker = pool.begin().await?;
    sqlx::query(SCHEMA_LOCK).execute(&mut *blocker).await?;
    let (left, right, released) = tokio::join!(
        PgStore::open(url, PgWriteConfig::default()),
        PgStore::open(url, PgWriteConfig::default()),
        release_after_both_wait(pool, blocker),
    );
    let left = left?;
    let right = right?;
    left.close().await;
    right.close().await;
    released?;
    ordered_index(pool).await?;
    assert_eq!(snapshot(pool).await?, before);
    check_fast_reopen(url, pool).await?;
    let store = PgStore::open(url, PgWriteConfig::default()).await?;
    let claimed = store
        .claim_batch(&SweepId::new("upgrade".to_owned())?, 1000, 1000, 10)
        .await;
    store.close().await;
    let claimed = claimed?;
    assert_eq!(claimed.len(), 2, "live, complete, or unknown work claimed");
    assert!(claimed.iter().all(|lease| lease.generation() == 1));
    Ok(())
}

async fn install_legacy(pool: &PgPool) -> TestResult {
    let mut tx = pool.begin().await?;
    sqlx::query("DROP INDEX inventory.work_queue_pending_order")
        .execute(&mut *tx)
        .await?;
    sqlx::query(OLD_INDEX).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn check_read_then_write(url: &DatabaseUrl, pool: &PgPool) -> TestResult {
    seed(url, pool).await?;
    install_legacy(pool).await?;
    let mut reader = pool.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
        .fetch_one(&mut *reader)
        .await?;
    assert_eq!(count, 5);
    let (opened, written) = tokio::join!(
        PgStore::open(url, PgWriteConfig::default()),
        write_after_migration_waits(pool, reader),
    );
    opened?.close().await;
    written?;
    ordered_index(pool).await?;
    let changed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE generation=1")
            .fetch_one(pool)
            .await?;
    assert_eq!(changed, 5);
    Ok(())
}

async fn write_after_migration_waits(
    pool: &PgPool,
    mut reader: Transaction<'_, Postgres>,
) -> TestResult {
    let written: TestResult<u64> = async {
        tokio::time::timeout(Duration::from_secs(10), wait_for_table_lock(pool)).await??;
        Ok(
            sqlx::query("UPDATE inventory.work_queue SET generation=generation+1")
                .execute(&mut *reader)
                .await?
                .rows_affected(),
        )
    }
    .await;
    // Release the reader even if the wait or write fails, so open can finish.
    if written.is_ok() {
        reader.commit().await?;
    } else {
        reader.rollback().await?;
    }
    assert_eq!(written?, 5);
    Ok(())
}

async fn wait_for_table_lock(pool: &PgPool) -> Result<(), sqlx::Error> {
    loop {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='relation' \
             AND relation='inventory.work_queue'::regclass AND NOT granted \
             AND mode='AccessExclusiveLock')",
        )
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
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
    // Always release the blocker, including on timeout, so join can finish.
    blocker.rollback().await?;
    waited??;
    Ok(())
}

async fn check_fast_reopen(url: &DatabaseUrl, pool: &PgPool) -> TestResult {
    let before = ordered_index(pool).await?;
    let mut blocker = pool.begin().await?;
    sqlx::query(SCHEMA_LOCK).execute(&mut *blocker).await?;
    let reopened = tokio::time::timeout(
        Duration::from_secs(5),
        PgStore::open(url, PgWriteConfig::default()),
    )
    .await;
    blocker.rollback().await?;
    reopened??.close().await;
    assert_eq!(ordered_index(pool).await?, before);
    Ok(())
}

async fn check_coexisting(url: &DatabaseUrl, pool: &PgPool) -> TestResult {
    let before = ordered_index(pool).await?;
    sqlx::query(OLD_INDEX).execute(pool).await?;
    let store = PgStore::open(url, PgWriteConfig::default()).await?;
    store.close().await;
    assert_eq!(ordered_index(pool).await?, before);
    check_fast_reopen(url, pool).await
}

async fn seed(url: &DatabaseUrl, pool: &PgPool) -> TestResult {
    let works = (1..=5).map(work).collect::<TestResult<Vec<_>>>()?;
    let store = PgStore::open(url, PgWriteConfig::default()).await?;
    let seeded = store.seed_works(&works).await;
    store.close().await;
    seeded?;
    sqlx::query(
        "WITH ordered AS (SELECT scope_key,row_number() OVER(ORDER BY scope_key) AS n \
         FROM inventory.work_queue) UPDATE inventory.work_queue w SET \
         state=CASE o.n WHEN 1 THEN 0 WHEN 2 THEN 1 WHEN 3 THEN 1 WHEN 4 THEN 2 ELSE 3 END,\
         lease_until=CASE o.n WHEN 2 THEN 10 WHEN 3 THEN 50000 ELSE 0 END,\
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
