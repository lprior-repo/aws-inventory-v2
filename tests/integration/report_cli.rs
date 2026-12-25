//! `aws-inventory report` end to end against a disposable PostgreSQL 18
//! database with the production schema of the embedded catalog: the
//! database source and a `.snap` source the snapshot command wrote, with a
//! cost section and library queries, in every format; refusals leave no
//! output; an existing output is never replaced
//! (specs/tla/client_report).

#![allow(
    clippy::indexing_slicing,
    reason = "JSON fixture lookups in a test that fails on any mismatch"
)]

#[allow(dead_code, reason = "the cost tests use the rest of the fixture")]
#[path = "cost_cli/fixture.rs"]
mod cost_fixture;
mod waste;

use inventory_assessment::report::json::decode;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    record::{Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use inventory_engine::inventory::SchemaRegistry;
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

type TestResult<T = ()> = anyhow::Result<T>;

const A: &str = "111111111111";
const B: &str = "222222222222";
const NOBODY: &str = "333333333333";
const EAST: &str = "us-east-1";
const ENV: &str = "REPORT_TEST_DATABASE_URL";
const INSTANCE: &str = "AWS::EC2::Instance";
const VOLUME: &str = "AWS::EC2::Volume";
/// The bill's stored resource (`cost_cli`'s rich export uses it in A).
const BILLED: &str = "i-0123456789abcdef0";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn report_writes_every_format_from_both_sources_and_refuses_without_output() -> TestResult {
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
    roots: &[(&str, &str)],
    outcome: &str,
) -> TestResult {
    for (service, operation) in roots {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,$2,10)
             ON CONFLICT (sweep_id,scope_key) DO UPDATE SET outcome=EXCLUDED.outcome",
        )
        .bind(root_key(account, EAST, service, operation))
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

/// A record with `path` set to `state` (nested maps for longer paths).
fn record(path: &[u32], state: &str) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(4_096, 16, 4)?;
    builder.begin_map(None)?;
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
    builder.end()?;
    Ok(builder.finish()?)
}

async fn store(pool: &PgPool, kind: &str, account: &str, id: &str, record: &Record) -> TestResult {
    let hash = record.content_hash(&Exclusions::none())?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,NULL,$5,10,20)",
    )
    .bind(account)
    .bind(EAST)
    .bind(kind)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .execute(pool)
    .await?;
    let table: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
        .bind(kind)
        .fetch_one(pool)
        .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{table}\"(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,$4,10,20,$5)"
    )))
    .bind(account)
    .bind(EAST)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .bind(record.as_bytes())
    .execute(pool)
    .await?;
    Ok(())
}

struct Fixture {
    url: String,
    files: tempfile::TempDir,
    catalog: PathBuf,
    other_catalog: PathBuf,
    history: PathBuf,
    cur: cost_fixture::ExportDir,
}

impl Fixture {
    fn out(&self, name: &str) -> PathBuf {
        self.files.path().join("out").join(name)
    }

    fn report(&self, args: &[&str]) -> TestResult<Output> {
        Ok(Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .arg("report")
            .args(args)
            .env_clear()
            // Winsock and the system resolver need SystemRoot on Windows.
            .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
            .env(ENV, &self.url)
            .env("RUST_LOG", "off")
            .output()?)
    }

    fn database(&self, format: &str, output: &Path, extra: &[&str]) -> TestResult<Output> {
        let mut args = vec!["--format", format, "--output"];
        let output = output.to_str().ok_or_else(|| anyhow::anyhow!("path"))?;
        let catalog = self
            .catalog
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("path"))?;
        args.extend([output, "--catalog", catalog, "--database-env", ENV]);
        args.extend(extra);
        self.report(&args)
    }

    fn cost_args(&self) -> TestResult<Vec<String>> {
        let dir = self.cur.path();
        Ok(vec![
            "--cur-dir".to_owned(),
            dir.to_str()
                .ok_or_else(|| anyhow::anyhow!("path"))?
                .to_owned(),
            "--period".to_owned(),
            cost_fixture::PERIOD.to_owned(),
        ])
    }

    fn snapshot(
        &self,
        format: &str,
        output: &Path,
        as_of: i64,
        extra: &[&str],
    ) -> TestResult<Output> {
        let as_of = as_of.to_string();
        let mut args = vec!["--format", format, "--output"];
        let output = output.to_str().ok_or_else(|| anyhow::anyhow!("path"))?;
        let catalog = self
            .catalog
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("path"))?;
        let history = self
            .history
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("path"))?;
        args.extend([
            output,
            "--catalog",
            catalog,
            "--history-dir",
            history,
            "--as-of-local-ms",
            &as_of,
        ]);
        args.extend(extra);
        self.report(&args)
    }

    /// The parent of every output holds only what a successful run left.
    fn out_entries(&self) -> TestResult<Vec<String>> {
        let mut names = fs::read_dir(self.files.path().join("out"))?
            .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }
}

fn published(output: &Output) -> TestResult {
    check!(
        output.status.success(),
        "report failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// A refusal: exit 3, nothing on standard output, the reason on stderr.
fn refusal(output: &Output) -> TestResult<String> {
    check_eq!(output.status.code(), Some(3), "{output:?}");
    check!(
        output.stdout.is_empty(),
        "a refusal printed {:?}",
        output.stdout
    );
    let stderr = String::from_utf8(output.stderr.clone())?;
    let rest = stderr
        .trim()
        .strip_prefix("aws-inventory: report refused: ")
        .ok_or_else(|| anyhow::anyhow!("unexpected refusal {stderr:?}"))?;
    Ok(rest.split(':').next().unwrap_or_default().to_owned())
}

fn json_report(path: &Path) -> TestResult<Value> {
    let text = fs::read_to_string(path)?;
    let decoded = decode(&text).map_err(|error| anyhow::anyhow!("{error}"))?;
    check_eq!(
        decoded
            .sections()
            .iter()
            .filter_map(|section| section["id"].as_str())
            .collect::<Vec<_>>(),
        ["inventory", "waste"],
    );
    decoded
        .extensions()
        .get("client_report")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("no client_report"))
}

fn cost_command(fixture: &Fixture, format: &str) -> TestResult<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .arg("cost")
        .args(fixture.cost_args()?)
        .args(["--format", format, "--database-env", ENV])
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, &fixture.url)
        .env("RUST_LOG", "off")
        .output()?;
    check!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

fn query_command(fixture: &Fixture, id: &str) -> TestResult<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["query", "execute", id, "--database-env", ENV])
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, &fixture.url)
        .env("RUST_LOG", "off")
        .output()?;
    check!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn rich_export() -> TestResult<cost_fixture::ExportDir> {
    use cost_fixture::*;
    let dir = ExportDir::new().map_err(|error| anyhow::anyhow!("{error}"))?;
    let mut stored = usage(ACCOUNT_A, 2.0);
    stored.resource = Some(BILLED);
    let mut not_stored = usage(ACCOUNT_B, 1.0);
    not_stored.resource = Some("i-0fedcba9876543210");
    let mut eur = usage(ACCOUNT_B, 0.35);
    eur.currency = "EUR";
    write_part(
        &dir.data("part-00001.snappy.parquet"),
        &[stored, not_stored, eur],
        Variant::Documented,
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;
    dir.manifest(&[ExportDir::uri("part-00001.snappy.parquet")], 3)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    Ok(dir)
}

async fn setup(url: &str, pool: &PgPool) -> TestResult<Fixture> {
    let bytes = aws_inventory::catalog::embedded();
    let runtime = RuntimeCatalog::from_bytes(bytes)?;
    let registry = SchemaRegistry::new(bytes, runtime.schemas().to_vec())?;
    inventory_engine::inventory::postgres::schema::create_fresh(pool, &registry).await?;
    for (account, id, state) in [
        (A, BILLED, "running"),
        (A, "i-2", "stopped"),
        (B, "i-3", "running"),
    ] {
        store(
            pool,
            INSTANCE,
            account,
            id,
            &record(&[26_130, 17_136], state)?,
        )
        .await?;
    }
    store(pool, VOLUME, A, "vol-1", &record(&[26_130], "in-use")?).await?;
    for account in [A, B] {
        observe(pool, account, &INSTANCE_ROOTS, "complete").await?;
    }
    observe(pool, A, &VOLUME_ROOTS, "complete").await?;
    let files = tempfile::tempdir()?;
    fs::create_dir(files.path().join("out"))?;
    let catalog = files.path().join("catalog");
    fs::write(&catalog, bytes)?;
    let other_catalog = files.path().join("other-catalog");
    // A valid catalog, but not the inventory's reviewed one.
    let (_, other_bytes) = super::read_support::catalog::registry(2, None)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    fs::write(&other_catalog, other_bytes)?;
    let history = files.path().join("history");
    fs::create_dir(&history)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&history, fs::Permissions::from_mode(0o700))?;
    }
    Ok(Fixture {
        url: url.to_owned(),
        files,
        catalog,
        other_catalog,
        history,
        cur: rich_export()?,
    })
}

fn clock_ms() -> TestResult<u64> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(u64::try_from(elapsed.as_millis())?)
}

async fn scenario(url: &str, pool: &PgPool) -> TestResult {
    let fixture = setup(url, pool).await?;
    let cost = fixture.cost_args()?;
    let cost: Vec<&str> = cost.iter().map(String::as_str).collect();

    // Database source, JSON, with cost and queries.
    let path = fixture.out("db.json");
    let mut extra = cost.clone();
    extra.extend([
        "--query", "Q11", "--query", "Q12", "--query", "Q21", "--query", "Q31",
    ]);
    let before = clock_ms()?;
    published(&fixture.database("json", &path, &extra)?)?;
    let after = clock_ms()?;
    let client = json_report(&path)?;
    let read_at = client["source"]["snapshot_time_ms"].as_u64();
    check!(
        read_at.is_some_and(|ms| (before..=after).contains(&ms)),
        "snapshot time {read_at:?}, run {before}..={after}"
    );
    let estate = &client["estate"];
    let sum: u64 = ["deployed", "excluded", "unknown", "unreadable"]
        .iter()
        .filter_map(|key| estate[*key].as_u64())
        .sum();
    check_eq!(sum, 4, "estate {estate}");
    check_eq!(estate["resources"], json!(4));
    check_eq!(client["source"]["kind"], json!("database"));
    check_eq!(client["scopes"].as_array().map(Vec::len), Some(5));
    check!(
        client["scopes"]
            .as_array()
            .is_some_and(|scopes| scopes.iter().all(|scope| scope["outcome"] == "complete")),
        "scopes {}",
        client["scopes"]
    );
    // The cost section is the cost command's, on the same data.
    let expected: Value = serde_json::from_str(&cost_command(&fixture, "json")?)?;
    check_eq!(client["cost"], expected);
    check_eq!(
        client["cost"]["candidate_match"],
        json!({"matched": 1, "unmatched": 2})
    );
    check_eq!(client["cost_scope"], json!("all accounts"));
    // Answers equal `query execute` on the same data; Q31 has nothing swept.
    let queries = client["queries"].as_array().cloned().unwrap_or_default();
    check_eq!(
        queries
            .iter()
            .map(|entry| entry["status"].clone())
            .collect::<Vec<_>>(),
        vec![
            json!("answered"),
            json!("answered"),
            json!("answered"),
            json!("withheld")
        ]
    );
    check_eq!(queries[0]["rows"], query_command(&fixture, "Q11")?["rows"]);
    check_eq!(queries[1]["rows"], json!([[A, 2], [B, 1]]));
    check_eq!(queries[2]["rows"], json!([[A, EAST, "vol-1"]]));
    check_eq!(queries[3]["reason"], json!("not_swept"));

    // --account: the section is the account; the cost stays all accounts.
    let path_b = fixture.out("b.json");
    let mut extra_b = cost.clone();
    extra_b.extend(["--account", B, "--query", "Q11"]);
    published(&fixture.database("json", &path_b, &extra_b)?)?;
    let client_b = json_report(&path_b)?;
    check_eq!(client_b["estate"]["resources"], json!(1));
    check_eq!(client_b["cost"], expected);
    check_eq!(client_b["queries"][0]["rows"], json!([[B, EAST, "i-3"]]));

    // CSV bundle: every file, cost.csv exactly the cost command's CSV.
    let bundle = fixture.out("bundle");
    let mut extra_csv = cost.clone();
    extra_csv.extend(["--query", "Q12"]);
    published(&fixture.database("csv", &bundle, &extra_csv)?)?;
    let mut names = fs::read_dir(&bundle)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    check_eq!(
        names,
        vec![
            "cost.csv",
            "estate.csv",
            "inventory.csv",
            "queries.csv",
            "report.csv",
            "scopes.csv",
            "waste.csv"
        ]
    );
    check_eq!(
        fs::read_to_string(bundle.join("cost.csv"))?,
        cost_command(&fixture, "csv")?
    );
    check_eq!(
        fs::read_to_string(bundle.join("estate.csv"))?
            .lines()
            .count(),
        5
    );
    check!(
        fs::read_to_string(bundle.join("queries.csv"))?
            .contains(&format!("Q12,ailib01.count_by_account,answered,,{A},,,,2,")),
        "queries.csv"
    );

    // PDF: opens and holds the appendix.
    let pdf = fixture.out("db.pdf");
    published(&fixture.database("pdf", &pdf, &cost)?)?;
    let text = pdf_text(&pdf)?;
    for needle in [
        "Executive summary",
        "Estate",
        "Cost",
        "all accounts",
        "Source",
    ] {
        check!(text.contains(needle), "{needle} missing from the PDF text");
    }
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lines = pdf_cost_lines(&expected)?;
    // USD and EUR, each with a total, accounts, regions and categories.
    check!(lines.len() >= 9, "too few cost lines to compare: {lines:?}");
    for line in lines {
        check!(words.contains(&line), "{line:?} missing from the PDF text");
    }

    // Never overwrite; the existing output keeps its bytes.
    let before = fs::read(&path)?;
    check_eq!(
        refusal(&fixture.database("json", &path, &[])?)?,
        "output_exists"
    );
    check_eq!(fs::read(&path)?, before);
    check_eq!(
        refusal(&fixture.database("csv", &bundle, &[])?)?,
        "output_exists"
    );

    // Refusals leave nothing behind.
    let entries = fixture.out_entries()?;
    let none = fixture.out("none.json");
    check_eq!(
        refusal(&fixture.database("json", &none, &["--account", NOBODY])?)?,
        "empty_selection"
    );
    check_eq!(
        refusal(&fixture.database("json", &none, &["--query", "Q15"])?)?,
        "invalid_query"
    );
    check_eq!(
        refusal(&fixture.database("json", &none, &["--query", "Q1"])?)?,
        "invalid_query"
    );
    let mut bad_cost = vec![
        "--cur-dir",
        "/nonexistent",
        "--period",
        cost_fixture::PERIOD,
    ];
    bad_cost.extend(["--account", A]);
    check_eq!(
        refusal(&fixture.database("json", &none, &bad_cost)?)?,
        "cost_refused"
    );
    let other = fixture
        .other_catalog
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("path"))?;
    let none_text = none.to_str().ok_or_else(|| anyhow::anyhow!("path"))?;
    let wrong = fixture.report(&[
        "--format",
        "json",
        "--output",
        none_text,
        "--catalog",
        other,
        "--database-env",
        ENV,
    ])?;
    check_eq!(refusal(&wrong)?, "catalog");
    // A query subject the catalog cannot register refuses before any read.
    let unregistered = fixture.report(&[
        "--format",
        "json",
        "--output",
        none_text,
        "--catalog",
        other,
        "--database-env",
        ENV,
        "--query",
        "Q11",
    ])?;
    check_eq!(refusal(&unregistered)?, "invalid_query");
    let unreachable = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args([
            "report",
            "--format",
            "json",
            "--output",
            none_text,
            "--catalog",
        ])
        .arg(&fixture.catalog)
        .args(["--database-env", ENV])
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, "postgres://nobody@127.0.0.1:9/none")
        .output()?;
    check_eq!(refusal(&unreachable)?, "db_unavailable");
    check_eq!(fixture.out_entries()?, entries);

    // The same data through a .snap file the snapshot command wrote.
    let written = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["snapshot", "--database-env", ENV, "--catalog"])
        .arg(&fixture.catalog)
        .arg("--history-dir")
        .arg(&fixture.history)
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, &fixture.url)
        .env("RUST_LOG", "off")
        .output()?;
    check!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    let snap_json = fixture.out("snap.json");
    published(&fixture.snapshot("json", &snap_json, i64::MAX / 2, &cost)?)?;
    let from_snap = json_report(&snap_json)?;
    check_eq!(from_snap["source"]["kind"], json!("snapshot"));
    check_eq!(from_snap["estate"], client["estate"]);
    check_eq!(from_snap["resources"], client["resources"]);
    check_eq!(from_snap["scopes"], client["scopes"]);
    check_eq!(from_snap["cost"], expected);
    let snap_pdf = fixture.out("snap.pdf");
    published(&fixture.snapshot("pdf", &snap_pdf, i64::MAX / 2, &[])?)?;
    check!(
        pdf_text(&snap_pdf)?.contains("snapshot"),
        "the PDF names its source"
    );
    published(&fixture.snapshot("csv", &fixture.out("snap-bundle"), i64::MAX / 2, &[])?)?;
    let entries = fixture.out_entries()?;
    check_eq!(
        refusal(&fixture.snapshot("json", &none, i64::MAX / 2, &["--query", "Q11"])?)?,
        "query_needs_database"
    );
    check_eq!(
        refusal(&fixture.snapshot("json", &none, 0, &[])?)?,
        "no_snapshot"
    );
    let history = fixture
        .history
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("path"))?;
    let other_snap = fixture.report(&[
        "--format",
        "json",
        "--output",
        none_text,
        "--catalog",
        other,
        "--history-dir",
        history,
        "--as-of-local-ms",
        "1",
    ])?;
    check!(
        !other_snap.status.success(),
        "another catalog file was accepted"
    );
    check_eq!(fixture.out_entries()?, entries);

    // A partial root scope makes the section partial and withholds the query.
    observe(pool, B, &INSTANCE_ROOTS[..1], "partial").await?;
    let partial = fixture.out("partial.json");
    published(&fixture.database("json", &partial, &["--query", "Q11"])?)?;
    let client = json_report(&partial)?;
    check_eq!(client["queries"][0]["reason"], json!("coverage_incomplete"));
    let decoded =
        decode(&fs::read_to_string(&partial)?).map_err(|error| anyhow::anyhow!("{error}"))?;
    let inventory = decoded
        .sections()
        .iter()
        .find(|section| section["id"] == "inventory")
        .ok_or_else(|| anyhow::anyhow!("missing inventory section"))?;
    check_eq!(
        inventory["is_green"],
        json!(false),
        "a partial scope left the inventory green"
    );
    Ok(())
}

/// Every amount of the cost command's JSON as the PDF's cost page words it.
fn pdf_cost_lines(cost: &Value) -> TestResult<Vec<String>> {
    let text = |value: &Value| {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| anyhow::anyhow!("not text: {value}"))
    };
    let list = |value: &Value| {
        value
            .as_array()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("not a list: {value}"))
    };
    let mut lines = Vec::new();
    for currency in list(&cost["currencies"])? {
        lines.push(format!(
            "{}: total {} over {} lines ({} rounded)",
            text(&currency["currency"])?,
            text(&currency["total"])?,
            currency["lines"],
            currency["rounded_lines"]
        ));
        for (field, label) in [
            ("accounts", "account"),
            ("regions", "region"),
            ("categories", "category"),
        ] {
            for bucket in list(&currency[field])? {
                lines.push(format!(
                    "{label} {}: {} ({} lines)",
                    text(&bucket[label])?,
                    text(&bucket["total"])?,
                    bucket["lines"]
                ));
            }
        }
    }
    lines.push(format!(
        "{} matched, {} unmatched.",
        cost["candidate_match"]["matched"], cost["candidate_match"]["unmatched"]
    ));
    Ok(lines)
}

fn pdf_text(path: &Path) -> TestResult<String> {
    let output = Command::new("pdftotext").arg(path).arg("-").output()?;
    check!(
        output.status.success(),
        "pdftotext could not open {}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

/// Inserts `count` instances `prefix-NNNNN` in `account`, records included.
async fn bulk(pool: &PgPool, account: &str, prefix: &str, count: i32) -> TestResult {
    let record = record(&[26_130, 17_136], "running")?;
    let hash = record.content_hash(&Exclusions::none())?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) SELECT $1,$2,$3,$4||lpad(n::text,5,'0'),NULL,$5,10,20 FROM generate_series(1,$6) n",
    )
    .bind(account)
    .bind(EAST)
    .bind(INSTANCE)
    .bind(prefix)
    .bind(hash.as_bytes().as_slice())
    .bind(count)
    .execute(pool)
    .await?;
    let table: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
        .bind(INSTANCE)
        .fetch_one(pool)
        .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{table}\"(account,region,id,content_hash,first_seen,last_changed,record) SELECT account,region,id,content_hash,first_seen,last_changed,$1 FROM inventory.resources WHERE account=$2 AND id LIKE $3||'%'"
    )))
    .bind(record.as_bytes())
    .bind(account)
    .bind(prefix)
    .execute(pool)
    .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn bounds_refuse_whole_and_account_splits_the_section() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = bounds(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

async fn bounds(url: &str, pool: &PgPool) -> TestResult {
    let fixture = setup(url, pool).await?;
    // A holds 2 + 4,094 = 4,096 instances and a volume: 4,097 resources.
    bulk(pool, A, "i-bulk-", 4_094).await?;
    let entries = fixture.out_entries()?;
    let whole = fixture.out("whole.json");
    let refused = fixture.database("json", &whole, &[])?;
    let stderr = String::from_utf8_lossy(&refused.stderr).into_owned();
    check_eq!(refusal(&refused)?, "section_too_large");
    check!(
        stderr.contains("--account"),
        "the refusal names --account: {stderr}"
    );
    let only_a = fixture.database("json", &whole, &["--account", A])?;
    check_eq!(refusal(&only_a)?, "section_too_large");
    check_eq!(fixture.out_entries()?, entries);
    let only_b = fixture.out("b.json");
    published(&fixture.database("json", &only_b, &["--account", B])?)?;
    check_eq!(json_report(&only_b)?["estate"]["resources"], json!(1));
    // At exactly 4,096 the section is written; the PDF of it refuses.
    sqlx::query("DELETE FROM inventory.resources WHERE kind=$1")
        .bind(VOLUME)
        .execute(pool)
        .await?;
    let at_bound = fixture.out("a.json");
    published(&fixture.database("json", &at_bound, &["--account", A])?)?;
    check_eq!(json_report(&at_bound)?["estate"]["resources"], json!(4_096));
    let entries = fixture.out_entries()?;
    let pdf = fixture.out("a.pdf");
    check_eq!(
        refusal(&fixture.database("pdf", &pdf, &["--account", A])?)?,
        "output_too_large"
    );
    check_eq!(fixture.out_entries()?, entries);
    // More than 16,384 stored records: the read refuses, whatever --account.
    bulk(pool, B, "i-many-", 12_290).await?;
    check_eq!(
        refusal(&fixture.database("json", &whole, &["--account", B])?)?,
        "source_too_large"
    );
    check_eq!(fixture.out_entries()?, entries);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn a_commit_during_the_read_is_not_seen_and_an_honest_zero_is_reported() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = one_source(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn the_byte_bound_counts_record_bytes_only_and_refuses_by_name() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = byte_bound(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

/// An instance record of about `bytes` bytes.
fn large_record(bytes: usize) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(bytes + 1_024, 16, 4)?;
    builder.begin_map(None)?;
    let text = "x".repeat(bytes);
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(26_130)?)),
        ValueRef::Text(&text),
    )?;
    builder.end()?;
    Ok(builder.finish()?)
}

async fn byte_bound(url: &str, pool: &PgPool) -> TestResult {
    const MIB: usize = 1_048_576;
    let fixture = setup(url, pool).await?;
    // One resource the reader rejects on its own cannot be read in halves:
    // the run ends with an error and writes nothing.
    let max_tags = i32::try_from(inventory_core::inventory::MAX_RESOURCE_TAGS)?;
    sqlx::query(
        "INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value)
         SELECT r.account,r.region,r.kind,r.id,'key-'||n,'v'
         FROM inventory.resources r CROSS JOIN generate_series(0,$1) n
         WHERE r.id='vol-1'",
    )
    .bind(max_tags)
    .execute(pool)
    .await?;
    let entries = fixture.out_entries()?;
    let output = fixture.database("json", &fixture.out("tags.json"), &[])?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    check_eq!(output.status.code(), Some(1), "{stderr}");
    check!(stderr.contains("retained-byte budget"), "{stderr}");
    check!(output.stdout.is_empty(), "an error printed a result");
    check_eq!(fixture.out_entries()?, entries);
    sqlx::query("DELETE FROM inventory.tags WHERE id='vol-1'")
        .execute(pool)
        .await?;
    // 60 MiB of records is within the 64 MiB bound. The tags of the same
    // page, which the report does not use, must not count against it.
    for index in 0..5 {
        let id = format!("vol-large-{index}");
        store(pool, VOLUME, A, &id, &large_record(12 * MIB)?).await?;
    }
    bulk(pool, A, "i-tagged-", 300).await?;
    sqlx::query(
        "INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value)
         SELECT r.account,r.region,r.kind,r.id,'key-'||n,repeat('v',256)
         FROM inventory.resources r CROSS JOIN generate_series(1,50) n
         WHERE r.id LIKE 'i-tagged-%'",
    )
    .execute(pool)
    .await?;
    let within = fixture.out("within.json");
    published(&fixture.database("json", &within, &[])?)?;
    check_eq!(json_report(&within)?["estate"]["resources"], json!(309));
    // One more large record passes the bound: refused by name, not exit 1.
    store(pool, VOLUME, A, "vol-large-5", &large_record(12 * MIB)?).await?;
    let entries = fixture.out_entries()?;
    check_eq!(
        refusal(&fixture.database("json", &fixture.out("over.json"), &[])?)?,
        "source_too_large"
    );
    check_eq!(fixture.out_entries()?, entries);
    Ok(())
}

/// Waits until a session of the test database waits for a relation lock.
async fn wait_until_blocked(pool: &PgPool) -> TestResult {
    for _ in 0..600 {
        let blocked: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted AND locktype='relation'
             AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))",
        )
        .fetch_one(pool)
        .await?;
        if blocked {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    anyhow::bail!("the report never reached the locked table")
}

async fn one_source(url: &str, pool: &PgPool) -> TestResult {
    let fixture = setup(url, pool).await?;
    // `OneSource`: hold the report between its key page and its record page,
    // commit a new resource and a partial scope, then let it go on.
    let table: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
        .bind(INSTANCE)
        .fetch_one(pool)
        .await?;
    let mut writer = pool.begin().await?;
    sqlx::query(AssertSqlSafe(format!(
        "LOCK TABLE inventory.\"{table}\" IN ACCESS EXCLUSIVE MODE"
    )))
    .execute(&mut *writer)
    .await?;
    let path = fixture.out("one.json");
    let running = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["report", "--format", "json", "--output"])
        .arg(&path)
        .arg("--catalog")
        .arg(&fixture.catalog)
        .args(["--database-env", ENV, "--query", "Q12"])
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env(ENV, &fixture.url)
        .env("RUST_LOG", "off")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    wait_until_blocked(pool).await?;
    store(pool, VOLUME, B, "vol-new", &record(&[26_130], "available")?).await?;
    observe(pool, B, &INSTANCE_ROOTS, "partial").await?;
    writer.commit().await?;
    published(&running.wait_with_output()?)?;
    let client = json_report(&path)?;
    check_eq!(client["estate"]["resources"], json!(4));
    check!(
        client["scopes"]
            .as_array()
            .is_some_and(|scopes| scopes.iter().all(|scope| scope["outcome"] == "complete")),
        "a scope committed during the read is in the report: {}",
        client["scopes"]
    );
    check_eq!(client["queries"][0]["rows"], json!([[A, 2], [B, 1]]));
    // The next run sees the commit; its PDF names the partial scope's place.
    let after = fixture.out("after.pdf");
    published(&fixture.database("pdf", &after, &["--query", "Q12"])?)?;
    let text = pdf_text(&after)?;
    for needle in [
        "222222222222 us-east-1 ec2 DescribeInstances: partial",
        "222222222222 us-east-1 AWS::EC2::Volume vol-new: ",
        "withheld: coverage_incomplete",
    ] {
        check!(text.contains(needle), "{needle} missing from {text}");
    }

    // A swept account without volumes: answered, no rows, one CSV row.
    observe(pool, NOBODY, &VOLUME_ROOTS, "complete").await?;
    let zero = fixture.out("zero");
    published(&fixture.database("csv", &zero, &["--account", NOBODY, "--query", "Q21"])?)?;
    let queries = fs::read_to_string(zero.join("queries.csv"))?;
    check_eq!(queries.lines().count(), 2, "{queries}");
    check!(
        queries.contains("Q21,ailib02.identifiers,answered,,,,,,,no_rows"),
        "{queries}"
    );

    // A name the publisher rejects fails before any source is opened.
    let entries = fixture.out_entries()?;
    let named = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["report", "--format", "json", "--output"])
        .arg(fixture.out("con.json"))
        .arg("--catalog")
        .arg(&fixture.catalog)
        .args(["--database-env", ENV])
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .output()?;
    check_eq!(named.status.code(), Some(1), "{named:?}");
    check!(
        String::from_utf8_lossy(&named.stderr).contains("not a portable file name"),
        "{named:?}"
    );
    check_eq!(fixture.out_entries()?, entries);
    Ok(())
}
