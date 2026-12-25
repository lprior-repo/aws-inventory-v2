//! `aws-inventory query execute` and MCP `named_query` for library questions
//! against a disposable PostgreSQL database whose schema is created from the
//! embedded catalog (`specs/tla/query_library`).

use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    record::{Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use inventory_engine::inventory::SchemaRegistry;
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

type TestResult<T = ()> = anyhow::Result<T>;

const A: &str = "111111111111";
const B: &str = "222222222222";
const NEVER: &str = "333333333333";
const EAST: &str = "us-east-1";
const WEST: &str = "us-west-2";
const ENV: &str = "QUERY_LIBRARY_TEST_DATABASE_URL";
const INSTANCE: &str = "AWS::EC2::Instance";
const VOLUME: &str = "AWS::EC2::Volume";
const BUCKET: &str = "AWS::S3::Bucket";
const SNAPSHOT: &str = "AWS::EC2::Snapshot";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn library_questions_answer_complete_selections_and_refuse_everything_else() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = scenario(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

fn cli(url: &str, args: &[&str]) -> TestResult<Output> {
    Ok(Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .arg("query")
        .args(args)
        .env_clear()
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, url)
        .env("RUST_LOG", "off")
        .output()?)
}

fn answer(url: &str, args: &[&str]) -> TestResult<Value> {
    let mut full = vec!["execute"];
    full.extend(args);
    full.extend(["--database-env", ENV]);
    let output = cli(url, &full)?;
    check!(
        output.status.success(),
        "query {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// A refusal: exit 3, nothing on standard output, the reason on stderr.
fn refusal(url: &str, args: &[&str], with_database: bool) -> TestResult<String> {
    let mut full = vec!["execute"];
    full.extend(args);
    if with_database {
        full.extend(["--database-env", ENV]);
    }
    let output = cli(url, &full)?;
    check_eq!(output.status.code(), Some(3), "query {args:?}: {output:?}");
    check!(
        output.stdout.is_empty(),
        "a refusal printed {:?}",
        output.stdout
    );
    let stderr = String::from_utf8(output.stderr)?;
    Ok(stderr
        .trim()
        .strip_prefix("aws-inventory: query refused: ")
        .ok_or_else(|| anyhow::anyhow!("unexpected refusal {stderr:?}"))?
        .to_owned())
}

fn rows(value: &Value) -> Value {
    value.get("rows").cloned().unwrap_or(Value::Null)
}

fn scopes(value: &Value) -> Vec<(String, String)> {
    value
        .get("scopes")
        .and_then(Value::as_array)
        .map(|scopes| {
            scopes
                .iter()
                .map(|scope| {
                    (
                        scope
                            .pointer("/account_id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        scope
                            .pointer("/region")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The engine's scope key of a root plan in one account and region.
fn root_key(account: &str, region: &str, service: &str, operation: &str) -> Vec<u8> {
    let mut key = Vec::new();
    for part in [account, region, service, operation] {
        key.extend(u32::try_from(part.len()).unwrap_or(u32::MAX).to_be_bytes());
        key.extend(part.as_bytes());
    }
    key.push(0);
    key
}

async fn observe(
    pool: &PgPool,
    account: &str,
    region: &str,
    roots: &[(&str, &str)],
    outcome: &str,
) -> TestResult {
    for (service, operation) in roots {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,$2,10)
             ON CONFLICT (sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome",
        )
        .bind(root_key(account, region, service, operation))
        .bind(outcome)
        .execute(pool)
        .await?;
    }
    Ok(())
}

const INSTANCE_ROOTS: [(&str, &str); 2] = [
    ("ec2", "DescribeInstances"),
    ("ec2", "DescribeInstanceImageMetadata"),
];
const VOLUME_ROOTS: [(&str, &str); 1] = [("ec2", "DescribeVolumes")];
const BUCKET_ROOTS: [(&str, &str); 2] =
    [("s3", "ListBuckets"), ("amplifybackend", "ListS3Buckets")];

/// A record with `path` set to `state` (nested maps for longer paths).
fn record(path: &[u32], state: Option<&str>) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(4_096, 16, 4)?;
    builder.begin_map(None)?;
    if let Some(state) = state {
        let (last, parents) = path.split_last().ok_or_else(|| anyhow::anyhow!("path"))?;
        for parent in parents {
            builder.begin_map(Some(KeyRef::Field(FieldId::new(*parent)?)))?;
        }
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(*last)?)),
            ValueRef::Text(state),
        )?;
        for _ in parents {
            builder.end()?;
        }
    }
    builder.end()?;
    Ok(builder.finish()?)
}

async fn table(pool: &PgPool, kind: &str) -> TestResult<String> {
    Ok(
        sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
            .bind(kind)
            .fetch_one(pool)
            .await?,
    )
}

async fn store(
    pool: &PgPool,
    kind: &str,
    account: &str,
    region: &str,
    id: &str,
    record: &Record,
) -> TestResult {
    let hash = record.content_hash(&Exclusions::none())?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,NULL,$5,10,20)",
    )
    .bind(account)
    .bind(region)
    .bind(kind)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .execute(pool)
    .await?;
    let table = table(pool, kind).await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{table}\"(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,$4,10,20,$5)"
    )))
    .bind(account)
    .bind(region)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .bind(record.as_bytes())
    .execute(pool)
    .await?;
    Ok(())
}

/// One MCP server; stdin stays open until every response arrived (the server
/// cancels requests still running when its input closes).
fn mcp(url: &str, frames: &[&str]) -> TestResult<Vec<Value>> {
    use std::io::BufRead as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["mcp", "--database-env", ENV])
        .env_clear()
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, url)
        .env("RUST_LOG", "off")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| anyhow::anyhow!("MCP stdin"))?;
    let output = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("MCP stdout"))?;
    let mut responses = Vec::new();
    let mut lines = std::io::BufReader::new(output).lines();
    for frame in frames {
        input.write_all(frame.as_bytes())?;
        input.write_all(b"\n")?;
        input.flush()?;
        let line = lines
            .next()
            .ok_or_else(|| anyhow::anyhow!("MCP closed before answering {frame}"))??;
        responses.push(serde_json::from_str(&line)?);
    }
    drop(input);
    child.wait()?;
    Ok(responses)
}

async fn scenario(url: &str, pool: &PgPool) -> TestResult {
    let bytes = aws_inventory::catalog::embedded();
    let runtime = RuntimeCatalog::from_bytes(bytes)?;
    let registry = SchemaRegistry::new(bytes, runtime.schemas().to_vec())?;
    inventory_engine::inventory::postgres::schema::create_fresh(pool, &registry).await?;

    // Instances: A in two regions, B in one; every root key complete.
    for (account, region) in [(A, EAST), (A, WEST), (B, EAST)] {
        observe(pool, account, region, &INSTANCE_ROOTS, "complete").await?;
    }
    let state = [26_130, 17_136];
    for (account, region, id, value) in [
        (A, EAST, "i-1", Some("running")),
        (A, EAST, "i-2", Some("stopped")),
        (A, WEST, "i-3", Some("running")),
        (B, EAST, "i-4", None),
    ] {
        store(pool, INSTANCE, account, region, id, &record(&state, value)?).await?;
    }
    // A stale row: a later complete sweep no longer listed it.
    sqlx::query(
        "INSERT INTO inventory.resource_scopes(account,region,kind,id,scope_key,last_seen,missing_complete,observed_sweep) VALUES($1,$2,$3,'i-2',$4,10,1,'s1')",
    )
    .bind(A)
    .bind(EAST)
    .bind(INSTANCE)
    .bind(root_key(A, EAST, "ec2", "DescribeInstances"))
    .execute(pool)
    .await?;

    let identifiers = answer(url, &["Q11"])?;
    check_eq!(
        rows(&identifiers),
        json!([
            [A, EAST, "i-1"],
            [A, EAST, "i-2"],
            [A, WEST, "i-3"],
            [B, EAST, "i-4"]
        ])
    );
    check_eq!(
        scopes(&identifiers),
        vec![
            (A.to_owned(), EAST.to_owned()),
            (A.to_owned(), WEST.to_owned()),
            (B.to_owned(), EAST.to_owned())
        ]
    );
    check_eq!(
        identifiers.pointer("/query/name"),
        Some(&json!("ailib01.identifiers"))
    );
    check_eq!(
        identifiers.pointer("/filters"),
        Some(&json!({"account_id": null, "region": null}))
    );
    // The same answer by name, byte for byte.
    let by_name = cli(
        url,
        &["execute", "ailib01.identifiers", "--database-env", ENV],
    )?;
    let by_id = cli(url, &["execute", "Q11", "--database-env", ENV])?;
    check_eq!(by_name.stdout, by_id.stdout);
    check_eq!(rows(&answer(url, &["Q12"])?), json!([[A, 3], [B, 1]]));
    check_eq!(
        rows(&answer(url, &["Q11", "--account", A])?),
        json!([[A, EAST, "i-1"], [A, EAST, "i-2"], [A, WEST, "i-3"]])
    );
    let filtered = answer(url, &["Q13", "--account", A, "--region", WEST])?;
    check_eq!(rows(&filtered), json!([[WEST, 1]]));
    check_eq!(scopes(&filtered), vec![(A.to_owned(), WEST.to_owned())]);
    check_eq!(
        rows(&answer(url, &["Q14", "--region", EAST])?),
        json!([[A, EAST, "running", 1], [A, EAST, "stopped", 1]])
    );
    check_eq!(
        rows(&answer(url, &["Q15", "--account", B])?),
        json!([[B, EAST, "i-4", "not_captured"]])
    );

    // Volumes: a second subject, one root plan; account B never swept.
    observe(pool, A, EAST, &VOLUME_ROOTS, "complete").await?;
    store(
        pool,
        VOLUME,
        A,
        EAST,
        "vol-1",
        &record(&[26_130], Some("in-use"))?,
    )
    .await?;
    check_eq!(
        rows(&answer(url, &["Q24"])?),
        json!([[A, EAST, "in-use", 1]])
    );
    check_eq!(
        rows(&answer(url, &["ailib02.identifiers", "--region", EAST])?),
        json!([[A, EAST, "vol-1"]])
    );
    check_eq!(refusal(url, &["Q21", "--account", B], true)?, "not_swept");
    check_eq!(refusal(url, &["Q21", "--region", WEST], true)?, "not_swept");
    check_eq!(
        refusal(url, &["Q11", "--account", NEVER], true)?,
        "not_swept"
    );
    // A subject never swept at all, and one with no root plan in the catalog.
    check_eq!(refusal(url, &["Q31"], true)?, "not_swept");
    check_eq!(refusal(url, &["Q181"], true)?, "not_swept");

    // Coverage: one missing planned root key of A/us-west-2 refuses every
    // selection that includes it; B still answers.
    sqlx::query("DELETE FROM inventory.scope_outcomes WHERE scope_key=$1")
        .bind(root_key(A, WEST, "ec2", "DescribeInstanceImageMetadata"))
        .execute(pool)
        .await?;
    check_eq!(refusal(url, &["Q11"], true)?, "coverage_incomplete");
    check_eq!(
        refusal(url, &["Q11", "--account", A], true)?,
        "coverage_incomplete"
    );
    check_eq!(
        rows(&answer(url, &["Q11", "--account", A, "--region", EAST])?),
        json!([[A, EAST, "i-1"], [A, EAST, "i-2"]])
    );
    observe(pool, A, WEST, &INSTANCE_ROOTS, "partial").await?;
    check_eq!(refusal(url, &["Q12"], true)?, "coverage_incomplete");
    observe(pool, A, WEST, &INSTANCE_ROOTS, "complete").await?;
    check_eq!(rows(&answer(url, &["Q12"])?), json!([[A, 3], [B, 1]]));
    // A stored resource in a pair with no observed root scope (late gate).
    store(pool, INSTANCE, B, WEST, "i-5", &record(&state, None)?).await?;
    check_eq!(refusal(url, &["Q11"], true)?, "coverage_incomplete");
    check_eq!(
        refusal(url, &["Q11", "--region", WEST], true)?,
        "coverage_incomplete"
    );
    check_eq!(
        rows(&answer(url, &["Q12", "--region", EAST])?),
        json!([[A, 2], [B, 1]])
    );

    // Requests checked before any database access.
    check_eq!(refusal(url, &["Q11"], false)?, "database_required");
    check_eq!(
        refusal(url, &["Q11", "--account", ""], true)?,
        "invalid_filter"
    );
    check_eq!(
        refusal(url, &["Q11", "--region", "Nowhere"], true)?,
        "invalid_filter"
    );
    let base = url.rsplit_once('/').map_or(url, |(base, _)| base);
    check_eq!(
        refusal(
            &format!("{base}/no_such_query_library_database"),
            &["Q11"],
            true
        )?,
        "db_unavailable"
    );
    // Bundled samples still run offline, filters or not.
    let bundled = cli(url, &["execute", "Q1", "--account", ""])?;
    check!(bundled.status.success(), "{bundled:?}");

    // The stored catalog must be the embedded one.
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
        .bind([7_u8; 32].as_slice())
        .execute(pool)
        .await?;
    check_eq!(
        refusal(url, &["Q12", "--region", EAST], true)?,
        "catalog_mismatch"
    );
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
        .bind(runtime.source_digest().as_slice())
        .execute(pool)
        .await?;

    // Buckets: both root plans are account-scoped, so their keys are stored
    // under the Global region. A bucket stored under its own region has no
    // observed root scope there and is refused; one under Global answers.
    observe(pool, A, "global", &BUCKET_ROOTS, "complete").await?;
    check_eq!(rows(&answer(url, &["Q111"])?), json!([]));
    check_eq!(
        scopes(&answer(url, &["Q111"])?),
        vec![(A.to_owned(), "global".to_owned())]
    );
    store(
        pool,
        BUCKET,
        A,
        "global",
        "bucket-global",
        &record(&[3_222], Some(EAST))?,
    )
    .await?;
    check_eq!(
        rows(&answer(url, &["Q114"])?),
        json!([[A, "global", EAST, 1]])
    );
    store(
        pool,
        BUCKET,
        A,
        EAST,
        "bucket-regional",
        &record(&[3_222], Some(EAST))?,
    )
    .await?;
    check_eq!(refusal(url, &["Q111"], true)?, "coverage_incomplete");
    // Its own region has no observed root scope at all.
    check_eq!(
        refusal(url, &["Q111", "--region", EAST], true)?,
        "not_swept"
    );
    check_eq!(
        rows(&answer(url, &["Q111", "--region", "global"])?),
        json!([[A, "global", "bucket-global"]])
    );

    // More than one 1,000-key page of root scopes, then one past the cap.
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at)
         SELECT 's1', int4send(12)||convert_to(lpad(n::text,12,'0'),'UTF8')||int4send(9)||convert_to('us-east-1','UTF8')
                ||int4send(3)||convert_to('ec2','UTF8')||int4send(12)||convert_to('DescribeVpcs','UTF8')||'\\x00'::bytea,
                'complete', 10
         FROM generate_series(1,1500) n",
    )
    .execute(pool)
    .await?;
    let wide = answer(url, &["Q42"])?;
    check_eq!(rows(&wide), json!([]));
    check_eq!(scopes(&wide).len(), 1_500);
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at)
         SELECT 's1', int4send(12)||convert_to(lpad(n::text,12,'0'),'UTF8')||int4send(9)||convert_to('us-east-1','UTF8')
                ||int4send(3)||convert_to('ec2','UTF8')||int4send(12)||convert_to('DescribeVpcs','UTF8')||'\\x00'::bytea,
                'complete', 10
         FROM generate_series(1501,16385) n",
    )
    .execute(pool)
    .await?;
    check_eq!(refusal(url, &["Q42"], true)?, "too_many_scopes");
    check_eq!(
        rows(&answer(url, &["Q42", "--account", "000000000007"])?),
        json!([])
    );

    // One resource past the row cap refuses; a narrower selection answers.
    observe(pool, A, EAST, &[("ec2", "DescribeSnapshots")], "complete").await?;
    observe(pool, B, EAST, &[("ec2", "DescribeSnapshots")], "complete").await?;
    let snapshot = record(&[26_130], Some("completed"))?;
    store(pool, SNAPSHOT, B, EAST, "snap-b", &snapshot).await?;
    let hash = snapshot.content_hash(&Exclusions::none())?;
    let snapshots = table(pool, SNAPSHOT).await?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed)
         SELECT $1,$2,$3,'snap-'||lpad(n::text,5,'0'),NULL,$4,10,20 FROM generate_series(1,16384) n",
    )
    .bind(A)
    .bind(EAST)
    .bind(SNAPSHOT)
    .bind(hash.as_bytes().as_slice())
    .execute(pool)
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{snapshots}\"(account,region,id,content_hash,first_seen,last_changed,record)
         SELECT account,region,id,content_hash,10,20,$1 FROM inventory.resources WHERE kind=$2 AND account=$3"
    )))
    .bind(snapshot.as_bytes())
    .bind(SNAPSHOT)
    .bind(A)
    .execute(pool)
    .await?;
    check_eq!(
        rows(&answer(url, &["Q32", "--account", A])?),
        json!([[A, 16_384]])
    );
    check_eq!(refusal(url, &["Q32"], true)?, "too_many_rows");
    check_eq!(
        rows(&answer(url, &["Q32", "--account", B])?),
        json!([[B, 1]])
    );
    // q03's output cap: 16,384 identifiers are more than 10,000 rows.
    check_eq!(
        refusal(url, &["Q31", "--account", A], true)?,
        "result_too_large"
    );

    // MCP named_query for library ids, with and without filters.
    let responses = mcp(
        url,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q12","region":"us-east-1"}}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q11","account_id":"111111111111","region":"us-east-1"}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q21","account_id":"222222222222"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q11","limit":1,"account_id":"111111111111","region":"us-east-1"}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q1","limit":1}}}"#,
        ],
    )?;
    check_eq!(responses.len(), 5, "{responses:?}");
    // An answer is the tool's text; a refusal is a JSON-RPC error.
    let payload = |index: usize| -> TestResult<Value> {
        let response = responses
            .get(index)
            .ok_or_else(|| anyhow::anyhow!("response {index}"))?;
        if let Some(message) = response.pointer("/error/message") {
            return Ok(message.clone());
        }
        let text = response
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow::anyhow!("no tool text in {response}"))?;
        Ok(serde_json::from_str(text)?)
    };
    let counts = payload(0)?;
    check_eq!(rows(&counts), json!([[A, 2], [B, 1]]));
    check_eq!(counts.pointer("/status"), Some(&json!("complete")));
    let listed = payload(1)?;
    check_eq!(rows(&listed), json!([[A, EAST, "i-1"], [A, EAST, "i-2"]]));
    check_eq!(
        listed.pointer("/evidence_ids"),
        Some(&json!(["i-1", "i-2"]))
    );
    check_eq!(payload(2)?, json!("query refused: not_swept"));
    check_eq!(payload(3)?, json!("query refused: result_too_large"));
    check_eq!(
        payload(4)?.pointer("/status").cloned(),
        Some(json!("truncated"))
    );
    Ok(())
}
