mod postgres_support;

use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SweepId, WorkSpec};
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
    let mut expected = None;
    for sample in 0..WARMUP + SAMPLES {
        // The preceding claim expires at the next sample's logical clock, so
        // every sample sees the same eligible priority prefix. Live control
        // leases expire far beyond all sample clocks and remain unavailable.
        let generation = i64::from(sample).saturating_add(1);
        let now = generation.saturating_mul(1_000);
        let start = Instant::now();
        let leases = store
            .claim_batch_with_depth(&sweep, now, 1_000, LIMIT)
            .await?;
        let ns = start.elapsed().as_nanos();
        let pending = if mixed {
            count.saturating_sub(count / 4)
        } else {
            count
        };
        assert_eq!(
            leases.first().and_then(|lease| lease.pending_work()),
            Some(u64::from(pending))
        );
        assert_eq!(leases.len(), usize::from(LIMIT));
        assert!(leases.iter().all(|lease| lease.generation() == generation));
        let scopes: Vec<_> = leases.iter().map(|lease| lease.scope().clone()).collect();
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
        }
    }
    let writes = write_control(pool, &sweep).await?;
    println!(
        "DENSE_CLAIM_API rows={count} mixed={mixed} limit={LIMIT} warmup={WARMUP} \
         samples={SAMPLES} seed_ns={seed_ns} claim_ns={elapsed:?} \
         durable_queue_update_ns={writes:?} indexes={index_bytes:?}"
    );
    Ok(())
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

async fn configure(pool: &PgPool, sweep: &SweepId, mixed: bool) -> TestResult {
    sqlx::query(
        "WITH ordered AS MATERIALIZED (\
         SELECT scope_key,row_number() OVER(ORDER BY scope_key) AS ordinal \
         FROM inventory.work_queue WHERE sweep_id=$1) \
         UPDATE inventory.work_queue w SET \
         state=CASE WHEN NOT $2::bool THEN 0 WHEN o.ordinal%4=0 THEN 2 \
         WHEN o.ordinal%4=1 THEN 0 ELSE 1 END, \
         lease_until=CASE WHEN NOT $2::bool THEN 0 WHEN o.ordinal%4=3 THEN 1000000000 \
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
