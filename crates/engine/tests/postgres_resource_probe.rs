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
#[path = "postgres_support/pages.rs"]
mod pages;
mod postgres_support;

use inventory_core::inventory::{Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, Value};
use inventory_engine::inventory::{PgStore, PgWriteConfig, SweepId, WorkLease};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::time::Instant;

const ROWS: usize = 4096;
const PAYLOAD_BYTES: usize = 1024;
const SAMPLES: u8 = 5;
const WARMUP: u8 = 3;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; controlled resource-bearing performance probe"]
async fn resource_facet_throughput_probe() -> TestResult {
    for facets in [1_u16, 4, 16] {
        run(facets).await?;
    }
    Ok(())
}

async fn run(facets: u16) -> TestResult {
    pages::run(async |_, pool, url| run_open(pool, url, facets).await).await
}

async fn run_open(pool: &PgPool, url: &str, facets: u16) -> TestResult {
    let config = PgWriteConfig::default()
        .with_copy_min_rows(NonZeroUsize::new(64).ok_or("copy threshold is zero")?);
    let store = crate::postgres_resource_probe::catalog_store::open_store(url, config).await?;
    let result = measure(&store, pool, facets).await;
    store.close().await;
    result
}

async fn measure(store: &PgStore, pool: &PgPool, facets: u16) -> TestResult {
    parents(store, facets).await?;
    let (mut lease, new_ns) = populate(store, facets).await?;
    let current = facets.checked_sub(1).ok_or("no facets")?;
    check(pool, facets, i64::from(current)).await?;
    sqlx::query("ANALYZE inventory.resources,inventory.resource_facets,inventory.resource_scopes")
        .execute(pool)
        .await?;
    let mut unchanged_ns = Vec::new();
    let mut changed_ns = Vec::new();
    for sample in 0..SAMPLES.checked_add(WARMUP).ok_or("sample count overflow")? {
        let token = sample.checked_add(2).ok_or("token overflow")?;
        let observations = observations(current, i64::from(current))?;
        let page = pages::page(lease, observations, token, i64::from(token));
        let start = Instant::now();
        let (result, kept) = store.commit_page_keeping(page, 60_000).await?;
        let elapsed = u64::try_from(start.elapsed().as_nanos())?;
        if sample >= WARMUP {
            unchanged_ns.push(elapsed);
        }
        assert_eq!(result.stats, Default::default());
        lease = kept.ok_or("missing unchanged continuation lease")?;
    }
    for sample in 0..SAMPLES {
        let token = sample.checked_add(20).ok_or("token overflow")?;
        let observations = observations(current, i64::from(token))?;
        let page = pages::page(lease, observations, token, i64::from(token));
        let start = Instant::now();
        let (result, kept) = store.commit_page_keeping(page, 60_000).await?;
        changed_ns.push(u64::try_from(start.elapsed().as_nanos())?);
        assert_eq!(result.stats.resources_changed, u64::try_from(ROWS)?);
        lease = kept.ok_or("missing changed continuation lease")?;
        check(pool, facets, i64::from(token)).await?;
    }
    let output = serde_json::json!({
        "probe": "resource_facet_throughput",
        "resources": ROWS,
        "facets_per_resource": facets,
        "facet_payload_bytes": PAYLOAD_BYTES,
        "samples": SAMPLES,
        "unchanged_warmup_commits": WARMUP,
        "first_source_insert_ns": new_ns,
        "unchanged_commit_ns": unchanged_ns,
        "changed_commit_ns": changed_ns,
        "timed_boundary": "PgStore::commit_page_keeping including durable commit; excludes observation construction and claims",
        "scope": "single account, single continued page chain, one transaction per sample; no AWS or exports"
    });
    println!("RESOURCE_FACET_PROBE {}", serde_json::to_string(&output)?);
    store
        .finish_scope(lease, ScopeOutcome::Partial, 100, None)
        .await?;
    Ok(())
}

async fn parents(store: &PgStore, facets: u16) -> TestResult {
    let lease = pages::seed(store, "parents").await?;
    let observations = (0..facets)
        .map(|facet| pages::observation(&parent(facet), [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    let (_, kept) = store
        .commit_page_keeping(pages::page(lease, observations, 1, 2), 60_000)
        .await?;
    store
        .finish_scope(
            kept.ok_or("missing parent lease")?,
            ScopeOutcome::Partial,
            3,
            None,
        )
        .await?;
    let works = (0..facets)
        .map(|facet| pages::work("sources", Some(pages::key(&parent(facet))?)))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    Ok(())
}

async fn populate(store: &PgStore, facets: u16) -> TestResult<(WorkLease, u64)> {
    let sweep = SweepId::new("sources".to_owned())?;
    let claims = store.claim_batch(&sweep, 1, 60_000, facets).await?;
    let mut by_parent = BTreeMap::new();
    for lease in claims {
        let parent = lease
            .scope()
            .parent()
            .ok_or("source claim has no parent")?
            .id
            .as_str()
            .to_owned();
        if by_parent.insert(parent, lease).is_some() {
            return Err("duplicate source claim for parent".into());
        }
    }
    let mut retained = None;
    let mut first_ns = 0;
    for facet in 0..facets {
        let lease = by_parent
            .remove(&parent(facet))
            .ok_or_else(|| format!("missing source claim for {}", parent(facet)))?;
        let page = pages::page(lease, observations(facet, i64::from(facet))?, 1, 2);
        let start = Instant::now();
        let (result, kept) = store.commit_page_keeping(page, 60_000).await?;
        let elapsed = u64::try_from(start.elapsed().as_nanos())?;
        let kept = kept.ok_or("missing populated continuation lease")?;
        if facet == 0 {
            assert_eq!(result.stats.resources_inserted, u64::try_from(ROWS)?);
            first_ns = elapsed;
        } else {
            assert_eq!(result.stats.resources_changed, u64::try_from(ROWS)?);
        }
        if facet.checked_add(1) == Some(facets) {
            retained = Some(kept);
        } else {
            store
                .finish_scope(kept, ScopeOutcome::Partial, 3, None)
                .await?;
        }
    }
    Ok((retained.ok_or("no source lease retained")?, first_ns))
}

fn parent(facet: u16) -> String {
    format!("parent_{facet:02}")
}

fn observations(facet: u16, value: i64) -> TestResult<Vec<Observation>> {
    let payload = vec![u8::try_from(facet)?; PAYLOAD_BYTES];
    (0..ROWS)
        .map(|row| {
            let observation = pages::observation(
                &format!("resource_{row:06}"),
                [(2, Value::Int(value)), (5, Value::Bytes(payload.clone()))],
                Exclusions::none(),
            )?;
            Ok(observation.with_facet_precedence(facet))
        })
        .collect()
}

async fn check(pool: &PgPool, facets: u16, value: i64) -> TestResult {
    let expected_rows = i64::try_from(ROWS)?;
    let expected_facets = expected_rows
        .checked_mul(i64::from(facets))
        .ok_or("facet count overflow")?;
    let actual: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.resources WHERE id LIKE 'resource_%'),(SELECT count(*) FROM inventory.resource_facets WHERE id LIKE 'resource_%'),(SELECT count(*) FROM inventory.resource_scopes WHERE id LIKE 'resource_%'),(SELECT count(*) FROM inventory.kind_0 WHERE id LIKE 'resource_%' AND f_2=$1)",
    )
    .bind(value)
    .fetch_one(pool)
    .await?;
    assert_eq!(
        actual,
        (
            expected_rows,
            expected_facets,
            expected_facets,
            expected_rows
        )
    );
    Ok(())
}
