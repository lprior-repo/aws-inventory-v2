use super::{CLAIM, STANDALONE_CLAIM, TestResult, shared};
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Row};

const LIMIT: i64 = 256;
const CASES: [(i64, bool); 4] = [
    (23_263, false),
    (23_263, true),
    (100_000, false),
    (100_000, true),
];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; reports dense queue query plans"]
async fn dense_claim_plan_probe() -> TestResult {
    for (rows, mixed) in CASES {
        inspect(rows, mixed, false).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dense_claims_examine_a_bounded_candidate_prefix() -> TestResult {
    for (rows, mixed) in CASES {
        inspect(rows, mixed, true).await?;
    }
    Ok(())
}

async fn inspect(rows: i64, mixed: bool, enforce: bool) -> TestResult {
    for statement in [CLAIM, STANDALONE_CLAIM] {
        let database = TestDatabase::create(&admin_url()?).await?;
        let result = explain(database.url(), rows, mixed, statement).await;
        database.finish().await?;
        let plan = result?;
        let candidate = super::find_candidate(&plan).ok_or("missing claim candidate subplan")?;
        let (examined, sorts) = candidate_work(candidate)?;
        let (total_examined, _) =
            candidate_work(plan.pointer("/0/Plan").ok_or("missing claim plan")?)?;
        eprintln!(
            "DENSE_CLAIM_PLAN rows={rows} mixed={mixed} examined={examined} sorts={sorts} plan={plan}"
        );
        if enforce {
            assert!(
                examined <= 1_024.0,
                "claim scanned {examined} candidates: {candidate}"
            );
            assert_eq!(sorts, 0, "claim sorted its candidate queue: {candidate}");
            assert!(
                total_examined <= 1_280.0,
                "claim rescanned the queue after finding candidates: {total_examined} rows: {plan}"
            );
        }
    }
    Ok(())
}

fn candidate_work(candidate: &Value) -> TestResult<(f64, usize)> {
    let mut pending = vec![candidate];
    let mut examined = 0.0;
    let mut sorts: usize = 0;
    while let Some(node) = pending.pop() {
        if node["Relation Name"] == "work_queue" {
            let selected = node["Actual Rows"].as_f64().ok_or("missing row count")?;
            let rejected = node["Rows Removed by Filter"].as_f64().unwrap_or_default();
            let loops = node["Actual Loops"].as_f64().ok_or("missing loop count")?;
            examined += (selected + rejected) * loops;
        }
        if matches!(
            node["Node Type"].as_str(),
            Some("Sort" | "Incremental Sort")
        ) {
            sorts = sorts.saturating_add(1);
        }
        if let Some(children) = node["Plans"].as_array() {
            pending.extend(children);
        }
    }
    Ok((examined, sorts))
}

async fn prepare_dense_queue(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: i64,
    mixed: bool,
) -> TestResult {
    sqlx::query("CREATE SCHEMA inventory")
        .execute(&mut **tx)
        .await?;
    shared::create(tx).await?;
    sqlx::query("SET LOCAL search_path=inventory")
        .execute(&mut **tx)
        .await?;
    sqlx::query("SET LOCAL plan_cache_mode=force_generic_plan")
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO sweeps(sweep_id,account,started_at) VALUES('dense-claim','123456789012',0)",
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO work_queue(sweep_id,scope_key,bindings,state,generation,lease_until,last_complete) \
         SELECT 'dense-claim',decode('0000000c','hex') || convert_to('123456789012' || lpad(i::text,8,'0'),'UTF8'),''::bytea,\
         CASE WHEN NOT $2::bool THEN 0 WHEN i%4=0 THEN 2 WHEN i%4=1 THEN 0 ELSE 1 END,0,\
         CASE WHEN NOT $2::bool THEN 0 WHEN i%4=3 THEN 9223372036854775807 WHEN i%4=2 THEN 10 ELSE 0 END,\
         i%17 FROM generate_series(1,$1::bigint) g(i)",
    )
    .bind(count).bind(mixed).execute(&mut **tx).await?;
    sqlx::query("ANALYZE work_queue").execute(&mut **tx).await?;
    Ok(())
}

async fn explain(url: &str, count: i64, mixed: bool, statement: &str) -> TestResult<Value> {
    let mut connection = PgConnection::connect(url).await?;
    let mut tx = connection.begin().await?;
    prepare_dense_queue(&mut tx, count, mixed).await?;
    let mut expected: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM work_queue WHERE sweep_id='dense-claim' \
         AND (state=0 OR (state=1 AND lease_until<=1000)) ORDER BY last_complete,early_start DESC,md5(scope_key)::uuid,scope_key LIMIT $1",
    ).bind(LIMIT).fetch_all(&mut *tx).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) {statement}"
    )))
    .bind("dense-claim")
    .bind(60_000_i64)
    .bind(LIMIT)
    .fetch_one(&mut *tx)
    .await?;
    let actual: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT scope_key FROM work_queue WHERE generation=1 AND state=1 AND lease_until>1000 ORDER BY scope_key",
    ).fetch_all(&mut *tx).await?;
    expected.sort_unstable();
    assert_eq!(
        actual, expected,
        "claim changed its priority, eligibility, or limit"
    );
    tx.rollback().await?;
    connection.close().await?;
    Ok(serde_json::from_slice(row.try_get_raw(0)?.as_bytes()?)?)
}
