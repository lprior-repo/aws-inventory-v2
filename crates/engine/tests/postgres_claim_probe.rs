mod postgres_support;

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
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
        // Reset only previously claimed deadlines outside each measured arm.
        // Real leases use the database clock, not this synthetic API argument.
        expire_claimed(pool, &sweep).await?;
        let now = i64::from(sample).saturating_mul(2).saturating_add(1_000);
        let pending = if mixed {
            count.saturating_sub(count / 4)
        } else {
            count
        };
        let start = Instant::now();
        let (first, rest) = legacy_claim(store, &sweep, now, LIMIT).await?;
        let legacy_ns = start.elapsed().as_nanos();
        let legacy_scopes = verify_legacy_claim(first, rest, u64::from(pending))?;
        expire_claimed(pool, &sweep).await?;
        let next_now = now.saturating_add(1);
        let start = Instant::now();
        let leases = store
            .claim_batch_with_depth(&sweep, next_now, 60_000, LIMIT)
            .await?;
        let ns = start.elapsed().as_nanos();
        let generation = i64::from(sample).saturating_add(1).saturating_mul(2);
        let scopes = verify_batched_claim(&leases, u64::from(pending), generation, legacy_scopes);
        if let Some(expected) = &expected {
            assert_eq!(
                &scopes, expected,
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
    pending: u64,
) -> TestResult<Vec<ScopeKey>> {
    let first = first.ok_or_else(|| std::io::Error::other("legacy claim returned no lease"))?;
    assert_eq!(first.pending_work(), Some(pending));
    assert_eq!(rest.len(), usize::from(LIMIT.saturating_sub(1)));
    let mut scopes = Vec::with_capacity(usize::from(LIMIT));
    scopes.push(first.scope().clone());
    scopes.extend(rest.iter().map(|lease| lease.scope().clone()));
    scopes.sort_unstable();
    Ok(scopes)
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
