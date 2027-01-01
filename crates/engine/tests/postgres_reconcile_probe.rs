mod postgres_support;

use crate::postgres_page::pages;
use inventory_core::inventory::{Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, Value};
use inventory_engine::inventory::PgStore;
use postgres_support::TestResult;
use sqlx::PgPool;
use std::time::Instant;

const ROWS: usize = 64;
const WARMUP: u8 = 3;
const SAMPLES: u8 = 20;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn reference_free_changed_page_probe() -> TestResult {
    pages::run(measure).await
}

async fn measure(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    let lease = pages::seed(store, "reconcile-probe").await?;
    let (result, kept) = store
        .commit_page_keeping(pages::page(lease, observations(1)?, 1, 2), 60_000)
        .await?;
    assert_eq!(result.stats.resources_inserted, u64::try_from(ROWS)?);
    let mut resolved_lease = kept.ok_or("missing initial continuation lease")?;
    let mut elapsed_ns = Vec::new();
    let mut statement_counts = Vec::new();
    for sample in 0..WARMUP.checked_add(SAMPLES).ok_or("sample count overflow")? {
        let token = sample.checked_add(2).ok_or("token overflow")?;
        let at = i64::from(token).checked_add(1).ok_or("time overflow")?;
        let page = pages::page(resolved_lease, observations(i64::from(token))?, token, at);
        let before = calls(pool).await?;
        let start = Instant::now();
        let (resolved_result, resolved_kept) = store.commit_page_keeping(page, 60_000).await?;
        let elapsed = u64::try_from(start.elapsed().as_nanos())?;
        let statements = calls(pool)
            .await?
            .checked_sub(before)
            .ok_or("calls underflow")?;
        assert_eq!(
            resolved_result.stats.resources_changed,
            u64::try_from(ROWS)?
        );
        assert_eq!(resolved_result.stats.edges_changed, 0);
        if sample >= WARMUP {
            elapsed_ns.push(elapsed);
            statement_counts.push(statements);
        }
        resolved_lease = resolved_kept.ok_or("missing changed continuation lease")?;
    }
    let actual: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.resources),\
        (SELECT count(*) FROM inventory.edges),\
        (SELECT count(*) FROM inventory.unresolved_refs)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(actual, (i64::try_from(ROWS)?, 0, 0));
    println!(
        "REFERENCE_FREE_PROBE rows={ROWS} warmup={WARMUP} samples={SAMPLES} \
        commit_ns={elapsed_ns:?} non_transaction_statements={statement_counts:?}"
    );
    store
        .finish_scope(resolved_lease, ScopeOutcome::Partial, 100, None)
        .await?;
    Ok(())
}

fn observations(value: i64) -> TestResult<Vec<Observation>> {
    (0..ROWS)
        .map(|index| {
            pages::observation(
                &format!("resource_{index:04}"),
                [(2, Value::Int(value))],
                Exclusions::none(),
            )
        })
        .collect()
}

async fn calls(pool: &PgPool) -> TestResult<i64> {
    Ok(sqlx::query_scalar("SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query NOT IN('BEGIN','BEGIN ISOLATION LEVEL READ COMMITTED','COMMIT','ROLLBACK') AND query NOT LIKE '%pg_stat_statements%'")
        .fetch_one(pool)
        .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and preloaded pg_stat_statements"]
async fn reference_free_updates_do_not_pay_for_empty_graph_staging() -> TestResult {
    pages::run(statement_budget).await
}

async fn statement_budget(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    sqlx::query("CREATE EXTENSION pg_stat_statements")
        .execute(pool)
        .await?;
    let lease = pages::seed(store, "reference-free-budget").await?;
    let (_, kept) = store
        .commit_page_keeping(pages::page(lease, observations(1)?, 1, 2), 60_000)
        .await?;
    let page = pages::page(
        kept.ok_or("missing budget continuation")?,
        observations(2)?,
        2,
        3,
    );
    let before = calls(pool).await?;
    let result = store.commit_page(page).await?;
    let statements = calls(pool)
        .await?
        .checked_sub(before)
        .ok_or("calls underflow")?;
    assert_eq!(result.stats.resources_changed, u64::try_from(ROWS)?);
    assert_eq!(result.stats.edges_changed, 0);
    // Includes every lifecycle/reference/lease fence and the durable write path.
    // The warmed old path recorded 22 calls, but executed 26 SQL commands: repeated
    // prepared utility commands were undercounted by pg_stat_statements on PG18.
    // Also assert the absence of staging so that undercount cannot mask a return
    // of the temporary-table path.
    assert!(
        statements <= 17,
        "reference-free commit recorded {statements} statements"
    );
    let staging_calls: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(calls),0)::bigint FROM pg_stat_statements \
        WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) \
        AND query LIKE '%inventory_reference_%' \
        AND query NOT LIKE '%pg_stat_statements%'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(staging_calls, 0, "reference-free commits staged graph rows");
    Ok(())
}
