use super::{ACK, ACK_BATCH, INSERT, MAX_PROJECTION_ROWS};
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Row};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn healthy_accounting_skips_backlog_scans_for_publication_and_ack() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = verify(database.url()).await;
    database.finish().await?;
    result
}

fn is_outbox_scan(node: &Value) -> bool {
    node["Relation Name"] == "projection_outbox"
        && node["Actual Loops"].as_f64().is_some_and(|n| n > 0.0)
        && node["Node Type"]
            .as_str()
            .is_some_and(|name| name.ends_with("Scan"))
}

fn check_outbox_probe(node: &Value) -> TestResult<usize> {
    if node["Node Type"] == "Seq Scan" || node["Actual Rows"].as_f64().is_some_and(|n| n > 1.0) {
        return Err(format!("unexpected outbox scan {node}").into());
    }
    Ok(1)
}

async fn verify(url: &str) -> TestResult {
    let mut conn = PgConnection::connect(url).await?;
    let mut tx = conn.begin().await?;
    sqlx::raw_sql(
        "CREATE SCHEMA inventory;
         CREATE SEQUENCE inventory.projection_revision_seq START 100000;
         CREATE TEMP TABLE metadata(key text PRIMARY KEY,value bytea);
         CREATE TEMP TABLE projection_outbox(
           resource_key bytea PRIMARY KEY,revision bigint,deleted boolean,full_rebuild boolean);
         INSERT INTO projection_outbox SELECT int8send(n),n,false,false
            FROM generate_series(1::bigint,99999::bigint) n;
         INSERT INTO metadata VALUES('projection_outbox_pending_count',convert_to('99999','UTF8'));
         ANALYZE projection_outbox",
    )
    .execute(&mut *tx)
    .await?;
    let key = 9_i64.to_be_bytes().to_vec();
    for statement in [INSERT, ACK, ACK_BATCH] {
        let sql = format!("EXPLAIN (ANALYZE, TIMING OFF, FORMAT JSON) {statement}");
        let query = sqlx::query(AssertSqlSafe(sql)).bind(MAX_PROJECTION_ROWS);
        let row = if statement == INSERT {
            query.bind(vec![key.clone()]).bind(vec![false])
        } else if statement == ACK_BATCH {
            query.bind(vec![key.clone()]).bind(vec![100000_i64])
        } else {
            query.bind(&key).bind(100000_i64)
        }
        .fetch_one(&mut *tx)
        .await?;
        let plan: Value = serde_json::from_slice(row.try_get_raw(0)?.as_bytes()?)?;
        let mut nodes = vec![plan.pointer("/0/Plan").ok_or("missing root plan")?];
        let mut probes = 0;
        while let Some(node) = nodes.pop() {
            if is_outbox_scan(node) {
                probes += check_outbox_probe(node)?;
            }
            if let Some(children) = node["Plans"].as_array() {
                nodes.extend(children);
            }
        }
        if probes == 0 {
            return Err("no indexed outbox probes observed".into());
        }
    }
    tx.rollback().await?;
    Ok(())
}
