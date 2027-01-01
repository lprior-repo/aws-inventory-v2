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

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use md5::{Digest, Md5};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;
use std::time::Instant;

const LIMIT: u16 = 256;
const WARMUP: u32 = 3;
const SAMPLES: u32 = 20;
const CASES: [(u32, bool); 4] = [
    (23_263, false),
    (23_263, true),
    (100_000, false),
    (100_000, true),
];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; dense PgStore claim benchmark"]
async fn dense_claim_api_probe() -> TestResult {
    for (count, mixed) in CASES {
        run_case(count, mixed).await?;
    }
    Ok(())
}

async fn run_case(count: u32, mixed: bool) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let pool = PgPool::connect(database.url()).await?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let result = measure(&store, &pool, count, mixed).await;
    store.close().await;
    pool.close().await;
    database.finish().await?;
    result
}

async fn measure(store: &PgStore, pool: &PgPool, count: u32, mixed: bool) -> TestResult {
    let sweep = SweepId::new("dense-claim-probe".to_owned())?;
    let works = (0..count)
        .map(|index| work(&sweep, index))
        .collect::<TestResult<Vec<_>>>()?;
    let start = Instant::now();
    store.seed_works(&works).await?;
    let seed_ns = start.elapsed().as_nanos();
    drop(works);
    configure(pool, &sweep, mixed).await?;
    let index_bytes: Vec<(String, i64)> = sqlx::query_as(
        "SELECT indexrelname::text,pg_relation_size(indexrelid) FROM pg_stat_user_indexes \
         WHERE schemaname='inventory' AND relname='work_queue' ORDER BY indexrelname",
    )
    .fetch_all(pool)
    .await?;
    let mut elapsed = Vec::new();
    let mut legacy_elapsed = Vec::new();
    let mut expected = None;
    for sample in 0..WARMUP + SAMPLES {
        expire_claimed(pool, &sweep).await?;
        let now = i64::from(sample).saturating_mul(2).saturating_add(1_000);
        let pending = if mixed {
            count.saturating_sub(count / 4)
        } else {
            count
        };
        let next_start = Instant::now();
        let (first, rest) = legacy_claim(store, &sweep, now, LIMIT).await?;
        let legacy_ns = next_start.elapsed().as_nanos();
        let legacy_scopes = verify_legacy_claim(first, rest, LIMIT, u64::from(pending))?;
        expire_claimed(pool, &sweep).await?;
        let next_now = now.saturating_add(1);
        let next_start = Instant::now();
        let leases = store
            .claim_batch_with_depth(&sweep, next_now, 60_000, LIMIT)
            .await?;
        let ns = next_start.elapsed().as_nanos();
        let generation = i64::from(sample).saturating_add(1).saturating_mul(2);
        let scopes = verify_batched_claim(&leases, u64::from(pending), generation, legacy_scopes);
        if let Some(present_expected) = &expected {
            assert_eq!(
                &scopes, present_expected,
                "claim changed its eligible priority prefix"
            );
        } else {
            expected = Some(scopes);
        }
        if sample >= WARMUP {
            elapsed.push(ns);
            legacy_elapsed.push(legacy_ns);
        }
    }
    let writes = write_control(pool, &sweep).await?;
    println!(
        "DENSE_CLAIM_API rows={count} mixed={mixed} limit={LIMIT} warmup={WARMUP} \
         samples={SAMPLES} seed_ns={seed_ns} batched_claim_ns={elapsed:?} \
         legacy_two_tx_claim_ns={legacy_elapsed:?} \
         durable_queue_update_ns={writes:?} indexes={index_bytes:?}"
    );
    Ok(())
}
async fn legacy_claim(
    store: &PgStore,
    sweep: &SweepId,
    now: i64,
    limit: u16,
) -> TestResult<(Option<WorkLease>, Vec<WorkLease>)> {
    let first = store.claim_with_depth(sweep, now, 60_000).await?;
    let rest = store
        .claim_batch(sweep, now, 60_000, limit.saturating_sub(1))
        .await?;
    Ok((first, rest))
}
fn verify_legacy_claim(
    first: Option<WorkLease>,
    rest: Vec<WorkLease>,
    limit: u16,
    pending: u64,
) -> TestResult<Vec<ScopeKey>> {
    let resolved_first =
        first.ok_or_else(|| std::io::Error::other("legacy claim returned no lease"))?;
    require(
        resolved_first.pending_work() == Some(pending),
        "legacy first claim has unexpected pending depth",
    )?;
    require(
        rest.len() == usize::from(limit.saturating_sub(1)),
        "legacy follow-up claim returned an unexpected count",
    )?;
    let mut scopes = Vec::with_capacity(usize::from(limit));
    scopes.push(resolved_first.scope().clone());
    scopes.extend(rest.iter().map(|lease| lease.scope().clone()));
    Ok(scopes)
}

async fn compare_legacy_and_batch(
    store: &PgStore,
    pool: &PgPool,
    sweep: &SweepId,
    limit: u16,
    expected: &[ScopeKey],
    pending: u64,
    generation: i64,
) -> TestResult {
    expire_claimed(pool, sweep).await?;
    let (first, rest) = legacy_claim(store, sweep, 1_000, limit).await?;
    let legacy = verify_legacy_claim(first, rest, limit, pending)?;
    require(
        legacy == expected,
        "legacy claims do not follow SQL priority",
    )?;

    expire_claimed(pool, sweep).await?;
    let batch = store
        .claim_batch_with_depth(sweep, 1_001, 60_000, limit)
        .await?;
    require(
        scopes(&batch) == expected,
        "batch claim changed SQL priority",
    )?;
    assert_claim_depth(&batch, usize::from(limit), pending, generation)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; compact claim-order regression"]
async fn compact_postgres_fixture_preserves_exact_equal_priority_order_for_indexed_and_bulk_claims()
-> TestResult {
    compact_postgres_case("compact-indexed", LIMIT).await?;
    compact_postgres_case("compact-bulk", LIMIT.saturating_add(1)).await
}

async fn compact_postgres_case(sweep_name: &str, limit: u16) -> TestResult {
    const ROWS: u32 = 258;
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let url = DatabaseUrl::parse(database.url())?;
        let pool = PgPool::connect(database.url()).await?;
        let (registry, _) = registry(1, None)?;
        let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
        let result = compact_order_case(&store, &pool, sweep_name, ROWS, limit).await;
        store.close().await;
        pool.close().await;
        result
    }
    .await;
    let cleanup = database.finish().await.map_err(Into::into);
    result.and(cleanup)
}

async fn compact_order_case(
    store: &PgStore,
    pool: &PgPool,
    sweep_name: &str,
    rows: u32,
    limit: u16,
) -> TestResult {
    let sweep = SweepId::new(sweep_name.to_owned())?;
    let works = (0..rows)
        .map(|index| work(&sweep, index))
        .collect::<TestResult<Vec<_>>>()?;
    store.seed_works(&works).await?;
    let expected = expected_priority(pool, &sweep, usize::from(limit)).await?;
    require(
        expected.len() == usize::from(limit),
        "fixture does not contain the requested priority prefix",
    )?;
    require(
        expected != sorted_scopes(expected.clone()),
        "fixture priority prefix must differ from natural scope order",
    )?;
    require(
        expected == md5_priority(pool, &sweep, usize::from(limit)).await?,
        "equal-priority fixture must follow md5 then scope order",
    )?;
    compare_legacy_and_batch(store, pool, &sweep, limit, &expected, u64::from(rows), 2).await
}

fn require(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

async fn expected_priority(
    pool: &PgPool,
    sweep: &SweepId,
    limit: usize,
) -> TestResult<Vec<ScopeKey>> {
    let rows: Vec<(Vec<u8>, i64, bool)> = sqlx::query_as(
        "SELECT scope_key,last_complete,early_start FROM inventory.work_queue \
         WHERE sweep_id=$1 AND state IN (0,1) ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    decode_priorities(rows, limit)
}

async fn md5_priority(pool: &PgPool, sweep: &SweepId, limit: usize) -> TestResult<Vec<ScopeKey>> {
    let rows: Vec<(Vec<u8>, i64)> = sqlx::query_as(
        "SELECT scope_key,last_complete FROM inventory.work_queue \
         WHERE sweep_id=$1 AND state IN (0,1) ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    let mut priority = rows
        .into_iter()
        .map(|(scope, last_complete)| {
            let digest: [u8; 16] = Md5::digest(&scope).into();
            (last_complete, digest, scope)
        })
        .collect::<Vec<_>>();
    priority.sort_unstable_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.cmp(&right.2))
    });
    priority.truncate(limit);
    decode_scopes(priority.into_iter().map(|(_, _, scope)| scope))
}

fn decode_scopes(scopes: impl IntoIterator<Item = Vec<u8>>) -> TestResult<Vec<ScopeKey>> {
    scopes
        .into_iter()
        .map(|scope| Ok(inventory_engine::inventory::decode_scope_key(&scope)?))
        .collect()
}

fn decode_priorities(rows: Vec<(Vec<u8>, i64, bool)>, limit: usize) -> TestResult<Vec<ScopeKey>> {
    let mut priority = rows
        .into_iter()
        .map(|(scope, last_complete, early_start)| {
            let digest: [u8; 16] = Md5::digest(&scope).into();
            (last_complete, early_start, digest, scope)
        })
        .collect::<Vec<_>>();
    priority.sort_unstable_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| right.1.cmp(&left.1))
            .then_with(|| left.2.cmp(&right.2))
            .then_with(|| left.3.cmp(&right.3))
    });
    priority.truncate(limit);
    decode_scopes(priority.into_iter().map(|(_, _, _, scope)| scope))
}

fn scopes(leases: &[WorkLease]) -> Vec<inventory_core::inventory::ScopeKey> {
    leases.iter().map(|lease| lease.scope().clone()).collect()
}

fn sorted_scopes(
    mut scopes: Vec<inventory_core::inventory::ScopeKey>,
) -> Vec<inventory_core::inventory::ScopeKey> {
    scopes.sort_unstable();
    scopes
}

fn assert_claim_depth(
    leases: &[WorkLease],
    expected_count: usize,
    expected_depth: u64,
    generation: i64,
) -> TestResult {
    require(
        leases.len() == expected_count,
        "claim returned an unexpected count",
    )?;
    require(
        leases.first().and_then(WorkLease::pending_work) == Some(expected_depth),
        "first claim has unexpected pending depth",
    )?;
    require(
        leases.iter().all(|lease| lease.generation() == generation),
        "claim generations differ from the expected generation",
    )?;
    require(
        leases
            .iter()
            .skip(1)
            .all(|lease| lease.pending_work().is_none()),
        "pending depth was repeated after the first claim",
    )
}

fn verify_batched_claim(
    leases: &[WorkLease],
    pending: u64,
    generation: i64,
    legacy_scopes: Vec<ScopeKey>,
) -> Vec<ScopeKey> {
    assert_eq!(
        leases.first().and_then(|lease| lease.pending_work()),
        Some(pending)
    );
    assert_eq!(leases.len(), usize::from(LIMIT));
    assert!(leases.iter().all(|lease| lease.generation() == generation));
    let scopes: Vec<_> = leases.iter().map(|lease| lease.scope().clone()).collect();
    assert_eq!(legacy_scopes, scopes, "legacy and batched claims diverged");
    scopes
}

fn work(sweep: &SweepId, index: u32) -> TestResult<WorkSpec> {
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(&format!("us-east-{index:06}"))?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?)
}

async fn expire_claimed(pool: &PgPool, sweep: &SweepId) -> TestResult {
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id=$1 AND state=1 AND generation>0")
        .bind(sweep.as_str()).execute(pool).await?;
    Ok(())
}

async fn configure(pool: &PgPool, sweep: &SweepId, mixed: bool) -> TestResult {
    sqlx::query(
        "WITH ordered AS MATERIALIZED (\
         SELECT scope_key,row_number() OVER(ORDER BY scope_key) AS ordinal \
         FROM inventory.work_queue WHERE sweep_id=$1) \
         UPDATE inventory.work_queue w SET \
         state=CASE WHEN NOT $2::bool THEN 0 WHEN o.ordinal%4=0 THEN 2 \
         WHEN o.ordinal%4=1 THEN 0 ELSE 1 END, \
         lease_until=CASE WHEN NOT $2::bool THEN 0 WHEN o.ordinal%4=3 THEN 9223372036854775807 \
         WHEN o.ordinal%4=2 THEN 10 ELSE 0 END,last_complete=o.ordinal%17 \
         FROM ordered o WHERE w.sweep_id=$1 AND w.scope_key=o.scope_key",
    )
    .bind(sweep.as_str())
    .bind(mixed)
    .execute(pool)
    .await?;
    sqlx::query("VACUUM (ANALYZE) inventory.work_queue")
        .execute(pool)
        .await?;
    Ok(())
}

async fn write_control(pool: &PgPool, sweep: &SweepId) -> TestResult<Vec<u128>> {
    let keys: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 \
         AND generation>0 ORDER BY scope_key LIMIT $2",
    )
    .bind(sweep.as_str())
    .bind(i64::from(LIMIT))
    .fetch_all(pool)
    .await?;
    assert_eq!(keys.len(), usize::from(LIMIT));
    let mut elapsed = Vec::new();
    for sample in 0..WARMUP + SAMPLES {
        let start = Instant::now();
        let mut tx = pool.begin().await?;
        let updated = sqlx::query(
            "UPDATE inventory.work_queue SET state=CASE state WHEN 0 THEN 1 ELSE 0 END,\
             generation=generation+1,lease_until=lease_until+1000 \
             WHERE sweep_id=$1 AND scope_key=ANY($2::bytea[])",
        )
        .bind(sweep.as_str())
        .bind(&keys)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        tx.commit().await?;
        let ns = start.elapsed().as_nanos();
        assert_eq!(updated, u64::from(LIMIT));
        if sample >= WARMUP {
            elapsed.push(ns);
        }
    }
    Ok(elapsed)
}
