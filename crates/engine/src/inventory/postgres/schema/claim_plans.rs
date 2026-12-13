use super::super::lease::{CLAIM, STANDALONE_CLAIM};
use super::shared;
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Row};

#[path = "claim_plans/dense.rs"]
mod dense;
#[path = "claim_plans/property.rs"]
mod property;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn sparse_ready_work_uses_claim_index() -> TestResult {
    indexed_claim(0).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn sparse_expired_leases_use_claim_index() -> TestResult {
    indexed_claim(1).await
}

async fn indexed_claim(eligible_state: i64) -> TestResult {
    for statement in [CLAIM, STANDALONE_CLAIM] {
        let database = TestDatabase::create(&admin_url()?).await?;
        let plan = explain(database.url(), eligible_state, statement).await;
        database.finish().await?;
        let plan = plan?;
        let candidate = find_candidate(&plan).ok_or("missing claim candidate subplan")?;
        let mut nodes = vec![candidate];
        let mut indexed = false;
        while let Some(node) = nodes.pop() {
            assert_ne!(node["Node Type"], "Seq Scan", "{candidate}");
            if matches!(
                node["Index Name"].as_str(),
                Some(
                    "work_queue_ready"
                        | "work_queue_pending_order"
                        | "work_queue_pending_dispersed"
                )
            ) {
                indexed = true;
                // PostgreSQL reports averages per loop, including JSON 10.0 for
                // an integral count. Accept its numeric representation directly.
                let selected = node["Actual Rows"]
                    .as_f64()
                    .ok_or("index row count absent")?;
                let rejected = node["Rows Removed by Filter"].as_f64().unwrap_or_default();
                let examined = selected.mul_add(1.0, rejected);
                assert!(
                    (0.0..=10.0).contains(&examined),
                    "sparse claim examined historical rows: {candidate}"
                );
                assert_eq!(node["Actual Loops"].as_f64(), Some(1.0), "{candidate}");
            }
            if let Some(children) = node["Plans"].as_array() {
                nodes.extend(children);
            }
        }
        assert!(indexed, "{candidate}");
    }
    Ok(())
}

fn find_candidate(plan: &Value) -> Option<&Value> {
    let mut nodes = vec![plan.pointer("/0/Plan")?];
    while let Some(node) = nodes.pop() {
        if node["Subplan Name"] == "CTE candidate" {
            return Some(node);
        }
        if let Some(children) = node["Plans"].as_array() {
            nodes.extend(children);
        }
    }
    None
}

async fn explain(url: &str, eligible_state: i64, statement: &str) -> TestResult<Value> {
    let mut connection = PgConnection::connect(url).await?;
    let mut tx = connection.begin().await?;
    sqlx::query("CREATE SCHEMA inventory")
        .execute(&mut *tx)
        .await?;
    shared::create(&mut tx).await?;
    sqlx::query("SET LOCAL search_path = inventory")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES('sweep','123456789012',0)")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO work_queue(sweep_id,scope_key,bindings,state,generation,lease_until,last_complete) \
         SELECT 'sweep',decode('0000000c','hex') || convert_to('123456789012' || lpad(i::text,8,'0'),'UTF8'),''::bytea,\
         CASE WHEN i % 200 = 0 THEN $1::bigint ELSE 2 END,0,10,i FROM generate_series(1,2000) g(i)",
    )
    .bind(eligible_state)
    .execute(&mut *tx)
    .await?;
    sqlx::query("ANALYZE work_queue").execute(&mut *tx).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) {statement}"
    )))
    .bind("sweep")
    .bind(60_000_i64)
    .bind(10_i64)
    .fetch_one(&mut *tx)
    .await?;
    tx.rollback().await?;
    connection.close().await?;
    let plan = serde_json::from_slice(row.try_get_raw(0)?.as_bytes()?)?;
    eprintln!("sparse claim state={eligible_state}: {plan}");
    Ok(plan)
}
