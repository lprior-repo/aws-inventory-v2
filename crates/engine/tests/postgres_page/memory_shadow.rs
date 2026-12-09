use super::{TestResult, pages, registry};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    InventoryStore, MAX_COMMIT_BATCH_PAGES, MemorySweep, MemorySweepLimits, MemoryTrace, PgStore,
    StageLimits, SweepId, WorkSpec, decode_scope_key,
};
use sqlx::PgPool;
use std::{collections::BTreeSet, num::NonZeroUsize};
use tokio_util::sync::CancellationToken;

const N: usize = MAX_COMMIT_BATCH_PAGES + 3;
const AT: i64 = 1_000;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn empty_terminal_shadow_windows_publish_every_scope_or_roll_back_together() -> TestResult {
    pages::run(check).await
}

async fn check(store: &PgStore, pool: &PgPool, url: &str) -> TestResult {
    let (trace, expected) = staged().await?;
    sqlx::query(
        "ALTER TABLE inventory.scope_outcomes ADD CONSTRAINT reject_last_window CHECK (observed_at <> 1001)",
    )
    .execute(pool)
    .await?;
    let Err(error) = store.publish_memory_shadow(trace).await else {
        return Err("late window unexpectedly committed".into());
    };
    assert!(error.to_string().contains("reject_last_window"));
    let clean: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps),          (SELECT count(*) FROM inventory.work_queue), (SELECT count(*) FROM inventory.scope_outcomes)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(clean, (0, 0, 0));

    sqlx::query("ALTER TABLE inventory.scope_outcomes DROP CONSTRAINT reject_last_window")
        .execute(pool)
        .await?;
    let (trace, _) = staged().await?;
    let _ = store.publish_memory_shadow(trace).await?;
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
    reader.close().await;
    Ok(())
}

async fn staged() -> TestResult<(MemoryTrace, BTreeSet<ScopeKey>)> {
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
    for pos in 1..=N {
        let lease = memory
            .claim(&sweep, AT, 60_000)
            .await?
            .ok_or("missing claimed scope")?;
        let at = if pos == N { AT.saturating_add(1) } else { AT };
        let _ = memory
            .commit_page(pages::terminal_page(lease, Vec::new(), at))
            .await?;
    }
    Ok((memory.freeze()?, keys))
}
