#![allow(clippy::panic_in_result_fn)]

use super::support::{IsolatedDatabase, TestResult};
use inventory_control::{Contract, ControlStore, Options, OptionsSpec, ServiceName};
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn fresh_install_and_concurrent_upgrade_index_event_retention() -> TestResult {
    let database = IsolatedDatabase::new().await?;
    let result = exercise(&database).await;
    database.finish().await?;
    result
}

async fn exercise(database: &IsolatedDatabase) -> TestResult {
    let name = ServiceName::parse("retention-index-test")?;
    let contract = Contract::new(&[1; 32], &[2; 32], 0, 1)?;
    let options = Options::new(OptionsSpec {
        // Two is the minimum allowed by Options. Initialization must complete with
        // the lock-bearing session and one remaining pool slot.
        connections: 2,
        database_timeout_ms: 1_000,
        ..OptionsSpec::default()
    })?;

    let installed = ControlStore::open(&database.url, name.clone(), contract, options).await?;
    let fresh_index_valid: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass('inventory.fleet_control_event_job')),false)",
    )
    .fetch_one(&database.pool)
    .await?;
    assert!(
        fresh_index_valid,
        "fresh schema must install the event FK index"
    );
    installed.close().await;

    // Reproduce an older installed schema, which has the base marker but lacks the
    // event FK index. Existing terminal history must survive the additive migration.
    sqlx::query("DROP INDEX inventory.fleet_control_event_job")
        .execute(&database.pool)
        .await?;
    sqlx::query("INSERT INTO inventory.fleet_control_jobs(service,id,idempotency_key,label,state,finished_ms) SELECT $1,lpad(series.n::text,36,'0'),lpad(series.n::text,36,'0'),'',2,1 FROM generate_series(1,512) AS series(n)")
        .bind(name.as_str())
        .execute(&database.pool)
        .await?;
    sqlx::query("INSERT INTO inventory.fleet_control_events(service,job,kind,attempt) SELECT job.service,job.id,'completed',1 FROM inventory.fleet_control_jobs AS job CROSS JOIN generate_series(1,4) AS event(n) WHERE job.service=$1")
        .bind(name.as_str())
        .execute(&database.pool)
        .await?;
    sqlx::query("ANALYZE inventory.fleet_control_events")
        .execute(&database.pool)
        .await?;

    // Pause CREATE INDEX CONCURRENTLY after schema registration has completed.
    // A pre-upgrade binary uses the legacy transaction advisory lock, so it must
    // be able to acquire and release that key while the additive index build runs.
    let mut blocker = database.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.fleet_control_events IN SHARE MODE")
        .execute(&mut *blocker)
        .await?;
    let first_url = database.url.clone();
    let second_url = database.url.clone();
    let first_name = name.clone();
    let second_name = name.clone();
    let first_task =
        tokio::spawn(
            async move { ControlStore::open(&first_url, first_name, contract, options).await },
        );
    let second_task = tokio::spawn(async move {
        ControlStore::open(&second_url, second_name, contract, options).await
    });
    let index_wait = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let building: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE application_name='inventory-control' AND query ILIKE 'CREATE INDEX CONCURRENTLY%' AND wait_event_type='Lock')",
            )
            .fetch_one(&database.pool)
            .await?;
            if building {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok::<(), sqlx::Error>(())
    })
    .await;
    if !matches!(index_wait, Ok(Ok(()))) {
        blocker.commit().await?;
        drop(first_task.await);
        drop(second_task.await);
        return Err(std::io::Error::other(
            "new initializer did not reach its concurrent index build",
        )
        .into());
    }

    let legacy_pool = database.pool.clone();
    let legacy_name = name.as_str().to_owned();
    let legacy_insert_name = legacy_name.clone();
    let legacy_contract = contract.bytes().to_vec();
    let mut legacy_task = tokio::spawn(async move {
        let mut tx = legacy_pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(21413,1)")
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO inventory.fleet_control_services(name,contract) VALUES($1,$2) ON CONFLICT(name) DO NOTHING")
            .bind(legacy_insert_name)
            .bind(legacy_contract)
            .execute(&mut *tx)
            .await?;
        let _: Vec<u8> = sqlx::query_scalar(
            "SELECT contract FROM inventory.fleet_control_services WHERE name=$1",
        )
        .bind(legacy_name)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await
    });
    let legacy_finished = tokio::time::timeout(Duration::from_secs(2), &mut legacy_task).await;
    // Keep the real build blocked past the normal database budget. The default
    // startup timeout and both server-side deadlines would fail this upgrade.
    tokio::time::sleep(Duration::from_millis(
        u64::from(options.spec().database_timeout_ms) + 250,
    ))
    .await;
    blocker.commit().await?;
    match legacy_finished {
        Ok(joined) => joined??,
        Err(_) => {
            drop(legacy_task.await);
            return Err(std::io::Error::other(
                "legacy initializer remained blocked by additive index build",
            )
            .into());
        }
    }
    let first = first_task.await??;
    let second = second_task.await??;
    let upgraded_index_valid: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass('inventory.fleet_control_event_job')),false)",
    )
    .fetch_one(&database.pool)
    .await?;
    assert!(upgraded_index_valid, "upgrade must install a valid index");

    let event_plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN (COSTS OFF) SELECT 1 FROM inventory.fleet_control_events WHERE service=$1 AND job=lpad('1',36,'0')",
    )
    .bind(name.as_str())
    .fetch_all(&database.pool)
    .await?;
    assert!(
        event_plan.join("\n").contains("fleet_control_event_job"),
        "event cascade lookup should use the supporting index: {event_plan:?}"
    );
    let retained: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_control_jobs WHERE service=$1")
            .bind(name.as_str())
            .fetch_one(&database.pool)
            .await?;
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_control_events WHERE service=$1")
            .bind(name.as_str())
            .fetch_one(&database.pool)
            .await?;
    assert_eq!((retained, events), (512, 2_048));

    let lease = first.acquire().await?;
    assert_eq!(first.prune(&lease, i64::MAX, 1).await?, 1);
    let events_after_prune: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.fleet_control_events WHERE service=$1")
            .bind(name.as_str())
            .fetch_one(&database.pool)
            .await?;
    assert_eq!(events_after_prune, 2_044);
    first.release(&lease).await?;
    first.close().await;
    second.close().await;
    Ok(())
}
