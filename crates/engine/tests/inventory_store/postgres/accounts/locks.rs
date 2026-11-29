use super::*;
use inventory_core::inventory::ScopeOutcome;
use std::time::{Duration, Instant};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_page_does_not_wait_for_another_accounts_resource_group() -> TestResult {
    run(async |store, pool, _| foreign_group(store, pool, true).await).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn finished_scope_does_not_wait_for_another_accounts_resource_group() -> TestResult {
    run(async |store, pool, _| foreign_group(store, pool, false).await).await
}

async fn foreign_group(store: &PgStore, pool: &PgPool, page: bool) -> TestResult {
    collect(
        store,
        "lock-b",
        ACCOUNT_B,
        vec![observation(ACCOUNT_B, "b", "b")?],
    )
    .await?;
    store.seed_works(&[work("lock-a", ACCOUNT_A)?]).await?;
    let lease = claim(store, "lock-a", 100).await?;
    let mut blocker = pool.begin().await?;
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended(ROW($1::text,'us-east-1'::text,'AWS::Example::Thing'::text)::text,14))",
    )
    .bind(ACCOUNT_B)
    .execute(&mut *blocker)
    .await?;
    let action = async {
        if page {
            store
                .commit_page(support::page(lease, Vec::new(), true, None, 101))
                .await
                .map(|result| result.stats)
        } else {
            store
                .finish_scope(lease, ScopeOutcome::Partial, 101, None)
                .await
        }
    };
    let mut action = std::pin::pin!(action);
    let started = Instant::now();
    let result = tokio::time::timeout(Duration::from_secs(2), &mut action).await;
    let elapsed = started.elapsed();
    blocker.rollback().await?;
    let independent = match result {
        Ok(result) => {
            result?;
            true
        }
        Err(_) => {
            action.await?;
            false
        }
    };
    eprintln!(
        "account_completion_lock page={page} independent={independent} elapsed_us={}",
        elapsed.as_micros()
    );
    assert!(
        independent,
        "completion waited for another account's resource group"
    );
    Ok(())
}
