use super::{MIXED_ID, N, TestResult, pages, staged};
use inventory_engine::inventory::{MemoryTrace, PgStore, StoreError, decode_scope_key};
use sqlx::{Connection, PgConnection, PgPool};
use std::{collections::BTreeSet, time::Duration};
use tokio_util::sync::CancellationToken;

const WAIT: Duration = Duration::from_secs(5);
const RETRY_WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(10);

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn shadow_cancel_between_fences_allows_explicit_retry() -> TestResult {
    pages::run(async |store, pool, url| {
        let (trace, expected_scopes, expected_region) = staged(true).await?;
        cancel_while_waiting(store, pool, url, trace).await?;
        let fresh = PgPool::connect(url).await?;
        let rows: Vec<i64> = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.sweeps
             UNION ALL SELECT count(*) FROM inventory.work_queue
             UNION ALL SELECT count(*) FROM inventory.scope_outcomes
             UNION ALL SELECT count(*) FROM inventory.resources
             UNION ALL SELECT count(*) FROM inventory.tags
             UNION ALL SELECT count(*) FROM inventory.work_tokens
             UNION ALL SELECT count(*) FROM inventory.projection_outbox
             UNION ALL SELECT count(*) FROM inventory.resource_scopes
             UNION ALL SELECT count(*) FROM inventory.resource_facets",
        )
        .fetch_all(&fresh)
        .await?;
        assert_eq!(rows, [0; 9]);

        let (retry, _, _) = staged(true).await?;
        // A timeout is a terminal test failure; never retry an ambiguous COMMIT.
        let stats = tokio::time::timeout(RETRY_WAIT, store.publish_memory_shadow(retry)).await??;
        assert_eq!((stats.resources_inserted, stats.resources_changed, stats.resources_deleted), (1, 0, 0));
        let counts: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.sweeps),
                    (SELECT count(*) FROM inventory.sweeps WHERE completed=1),
                    (SELECT count(*) FROM inventory.work_queue),
                    (SELECT count(*) FROM inventory.work_queue WHERE state=2 AND generation=1 AND authority_generation=1 AND token IS NULL AND lease_until=0),
                    (SELECT count(*) FROM inventory.projection_outbox),
                    (SELECT count(*) FROM inventory.projection_outbox WHERE NOT deleted AND NOT full_rebuild)",
        )
        .fetch_one(&fresh)
        .await?;
        let scope_count = i64::try_from(N)?;
        assert_eq!(counts, (1, 1, scope_count, scope_count, 1, 1));
        let rows: Vec<(Vec<u8>, bool)> = sqlx::query_as(
            "SELECT scope_key, outcome='complete' AND detail IS NULL FROM inventory.scope_outcomes",
        )
        .fetch_all(&fresh)
        .await?;
        assert_eq!(rows.len(), N);
        assert!(rows.iter().all(|(_, complete)| *complete));
        let scopes = rows.iter().map(|(bytes, _)| decode_scope_key(bytes)).collect::<Result<BTreeSet<_>, _>>()?;
        assert_eq!(scopes, expected_scopes);
        let resources: Vec<(String, String)> = sqlx::query_as("SELECT region,id FROM inventory.resources")
            .fetch_all(&fresh).await?;
        assert_eq!(resources, [(expected_region.ok_or("missing fixture region")?, MIXED_ID.to_owned())]);
        fresh.close().await;
        Ok(())
    }).await
}

async fn cancel_while_waiting(
    store: &PgStore,
    pool: &PgPool,
    url: &str,
    trace: MemoryTrace,
) -> TestResult {
    let mut owner = PgConnection::connect(url).await?;
    let mut contender = PgConnection::connect(url).await?;
    let owner_pid = backend_pid(&mut owner).await?;
    let contender_pid = backend_pid(&mut contender).await?;
    let mut lifecycle = owner.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(14)")
        .execute(&mut *lifecycle)
        .await?;

    let token = CancellationToken::new();
    let publication = store.publish_memory_shadow_with_cancel(trace, &token);
    tokio::pin!(publication);
    let acquire_reference = async {
        sqlx::query("SELECT pg_advisory_xact_lock(14,2)")
            .execute(&mut contender)
            .await
    };
    tokio::pin!(acquire_reference);
    let result = async {
        let publisher_pid = tokio::select! {
            r = wait_for_chain(pool, owner_pid, None) => r?,
            r = &mut publication => return Err(format!("publication did not wait on lifecycle: {r:?}").into()),
        };
        tokio::select! {
            r = wait_for_chain(pool, owner_pid, Some(contender_pid)) => {
                if r? != publisher_pid {
                    return Err("publisher identity changed while checking the chain".into());
                }
            }
            r = &mut publication => return Err(format!("publication resolved before contender waited: {r:?}").into()),
            r = &mut acquire_reference => return Err(format!("contender resolved before observing reference wait: {r:?}").into()),
        }
        token.cancel();
        if !matches!(tokio::time::timeout(WAIT, &mut publication).await?, Err(StoreError::Cancelled)) {
            return Err("expected typed cancellation while lifecycle was held".into());
        }
        Ok::<_, Box<dyn std::error::Error>>(())
    }.await;
    // The typed return is not a server disconnect receipt. Release the holder
    // even when verification fails; only then require the contender to finish.
    token.cancel();
    let released = tokio::time::timeout(WAIT, lifecycle.rollback()).await;
    result?;
    released??;
    tokio::time::timeout(WAIT, &mut acquire_reference).await??;
    Ok(())
}

async fn backend_pid(connection: &mut PgConnection) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(connection)
        .await
}

async fn wait_for_chain(pool: &PgPool, owner: i32, contender: Option<i32>) -> TestResult<i32> {
    let pid = tokio::time::timeout(WAIT, async {
        loop {
            let publisher = sqlx::query_scalar::<_, i32>(
                "SELECT s.pid FROM pg_stat_activity s
                 JOIN pg_locks r ON r.pid=s.pid JOIN pg_locks l ON l.pid=s.pid
                 WHERE s.application_name='aws-inventory'
                   AND r.locktype='advisory' AND r.mode='ExclusiveLock' AND r.granted
                   AND r.database=s.datid AND r.classid=14 AND r.objid=2 AND r.objsubid=2
                   AND l.locktype='advisory' AND l.mode='ExclusiveLock' AND NOT l.granted
                   AND l.database=s.datid AND l.classid=0 AND l.objid=14 AND l.objsubid=1
                   AND $1 = ANY(pg_blocking_pids(s.pid))
                   AND ($2::int IS NULL OR EXISTS(
                       SELECT 1 FROM pg_locks c WHERE c.pid=$2
                       AND c.locktype='advisory' AND c.mode='ExclusiveLock' AND NOT c.granted
                       AND c.database=s.datid AND c.classid=14 AND c.objid=2 AND c.objsubid=2
                       AND s.pid = ANY(pg_blocking_pids(c.pid))))",
            )
            .bind(owner)
            .bind(contender)
            .fetch_optional(pool)
            .await?;
            if let Some(pid) = publisher {
                return Ok::<_, sqlx::Error>(pid);
            }
            tokio::time::sleep(POLL).await;
        }
    })
    .await??;
    Ok(pid)
}
