use super::{TestResult, pages, registry};
use inventory_core::inventory::{AccountId, Observation, OperationId, Region, ScopeKey, ServiceId};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{
    InventoryStore, MAX_COMMIT_BATCH_PAGES, MemorySweep, MemorySweepLimits, MemoryTrace, PgStore,
    StageLimits, SweepId, WorkSpec, decode_scope_key,
};
use sqlx::PgPool;
use std::{collections::BTreeSet, num::NonZeroUsize};
use tokio_util::sync::CancellationToken;

const N: usize = MAX_COMMIT_BATCH_PAGES + 3;
const AT: i64 = 1_000;
const MIXED_ID: &str = "mixed-terminal-resource";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_shadow_windows_publish_every_scope_or_roll_back_together() -> TestResult {
    pages::run(async |store, pool, url| check(store, pool, url, false).await).await?;
    pages::run(async |store, pool, url| check(store, pool, url, true).await).await
}

async fn check(store: &PgStore, pool: &PgPool, url: &str, mixed: bool) -> TestResult {
    let (trace, expected, region) = staged(mixed).await?;
    sqlx::query(
        "ALTER TABLE inventory.scope_outcomes ADD CONSTRAINT reject_last_window CHECK (observed_at <> 1001)",
    )
    .execute(pool)
    .await?;
    let Err(error) = store.publish_memory_shadow(trace).await else {
        return Err("late window unexpectedly committed".into());
    };
    assert!(error.to_string().contains("reject_last_window"));
    let clean: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps),          (SELECT count(*) FROM inventory.work_queue), (SELECT count(*) FROM inventory.scope_outcomes), (SELECT count(*) FROM inventory.resources), (SELECT count(*) FROM inventory.projection_outbox)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(clean, (0, 0, 0, 0, 0));

    sqlx::query("ALTER TABLE inventory.scope_outcomes DROP CONSTRAINT reject_last_window")
        .execute(pool)
        .await?;
    let (resolved_trace, _, _) = staged(mixed).await?;
    let _ = store.publish_memory_shadow(resolved_trace).await?;
    let reader = PgPool::connect(url).await?;
    let state: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps WHERE completed=1),          (SELECT count(*) FROM inventory.work_queue WHERE state=2 AND generation=1 AND authority_generation=1 AND token IS NULL AND lease_until=0),          (SELECT count(*) FROM inventory.scope_outcomes WHERE outcome='complete' AND observed_at=1001 AND detail IS NULL)",
    )
    .fetch_one(&reader)
    .await?;
    assert_eq!(state, (1, i64::try_from(N)?, 1));
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_outcomes WHERE outcome='complete' AND detail IS NULL",
    )
    .fetch_all(&reader)
    .await?;
    let actual = rows
        .iter()
        .map(|bytes| decode_scope_key(bytes))
        .collect::<Result<BTreeSet<_>, _>>()?;
    assert_eq!(actual, expected);
    let resources: Vec<(String, String)> =
        sqlx::query_as("SELECT region,id FROM inventory.resources")
            .fetch_all(&reader)
            .await?;
    let expected_resources: Vec<_> = region
        .into_iter()
        .map(|item_region| (item_region, MIXED_ID.to_owned()))
        .collect();
    assert_eq!(resources, expected_resources);
    reader.close().await;
    Ok(())
}

async fn staged(mixed: bool) -> TestResult<(MemoryTrace, BTreeSet<ScopeKey>, Option<String>)> {
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("shadow-terminals".into())?;
    let (registry, _) = registry(1, None)?;
    let max = NonZeroUsize::new(N).ok_or("invalid item bound")?;
    let bytes = NonZeroUsize::new(1_048_576).ok_or("invalid byte bound")?;
    let limits = MemorySweepLimits {
        queue_scopes: max,
        queue_tokens: max,
        queue_bytes: bytes,
        stage: StageLimits {
            items: max,
            payload_bytes: bytes,
        },
        seed_items: max,
        seed_bytes: bytes,
    };
    let works = (1..=N)
        .map(|i| {
            let scope = ScopeKey::new(
                account.clone(),
                Region::parse(&format!("us-east-{i}"))?,
                ServiceId::parse("example")?,
                OperationId::parse("ListThings0")?,
                None,
            )?;
            Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?)
        })
        .collect::<TestResult<Vec<_>>>()?;
    let keys = works.iter().map(|spec| spec.scope().clone()).collect();
    let memory = MemorySweep::new(account.clone(), registry, limits, CancellationToken::new());
    memory.create_sweep_manifest(&sweep, &account).await?;
    memory.seed_works(&works).await?;
    let mut region = None;
    for pos in 1..=N {
        let lease = memory
            .claim(&sweep, AT, 60_000)
            .await?
            .ok_or("missing claimed scope")?;
        let at = if pos == N { AT.saturating_add(1) } else { AT };
        let observations = if mixed && pos == MAX_COMMIT_BATCH_PAGES / 2 {
            let fixture = pages::observation(MIXED_ID, [], Exclusions::none())?;
            let mut key = fixture.key().clone();
            key.region = lease.scope().region().clone();
            region = Some(key.region.as_str().to_owned());
            vec![Observation::new(
                key,
                fixture.record().clone(),
                &Exclusions::none(),
                None,
            )?]
        } else {
            Vec::new()
        };
        let _ = memory
            .commit_page(pages::terminal_page(lease, observations, at))
            .await?;
    }
    Ok((memory.freeze()?, keys, region))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn memory_shadow_waits_for_original_publication_fences() -> TestResult {
    pages::run(async |store, pool, url| check_fence(store, pool, url, Fence::References).await)
        .await?;
    pages::run(async |store, pool, url| check_fence(store, pool, url, Fence::Lifecycle).await).await
}

enum Fence {
    References,
    Lifecycle,
}

async fn check_fence(store: &PgStore, pool: &PgPool, url: &str, fence: Fence) -> TestResult {
    let (trace, _, _) = staged(false).await?;
    let (sql, class, object, count) = match fence {
        Fence::References => ("SELECT pg_advisory_xact_lock(14,2)", 14_i64, 2_i64, 2_i32),
        Fence::Lifecycle => ("SELECT pg_advisory_xact_lock(14)", 0, 14, 1),
    };
    let mut blocked = pool.begin().await?;
    let _ = sqlx::query(sql).execute(&mut *blocked).await?;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocked)
        .await?;
    let publication = store.publish_memory_shadow(trace);
    tokio::pin!(publication);
    tokio::select! {
        waiting = tokio::time::timeout(
            std::time::Duration::from_secs(4),
            wait_on_original_fence(pool, class, object, count, blocker),
        ) => waiting??,
        early = &mut publication => return Err(format!("publication resolved before its original fence: {early:?}").into()),
    }
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.sweeps")
        .fetch_one(pool)
        .await?;
    assert_eq!(visible, 0);
    blocked.commit().await?;
    let _ = publication.await?;
    let reader = PgPool::connect(url).await?;
    let completed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM inventory.sweeps WHERE completed=1")
            .fetch_one(&reader)
            .await?;
    assert_eq!(completed, 1);
    reader.close().await;
    Ok(())
}

async fn wait_on_original_fence(
    pool: &PgPool,
    class: i64,
    object: i64,
    count: i32,
    blocker: i32,
) -> TestResult {
    for _ in 0..100 {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory'
               AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
               AND NOT granted AND classid::bigint=$1 AND objid::bigint=$2 AND objsubid=$3
               AND $4 = ANY(pg_blocking_pids(pid)))",
        )
        .bind(class)
        .bind(object)
        .bind(count)
        .bind(blocker)
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("publication never waited on its original transaction lock".into())
}

#[path = "memory_shadow/cancellation.rs"]
mod cancellation;

#[path = "memory_shadow/populated.rs"]
mod populated;
