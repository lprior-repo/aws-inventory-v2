//! `aws-inventory snapshot` against a disposable PostgreSQL database with the
//! production schema (`schema::create_fresh`, which works on PostgreSQL 16
//! too), then `aws-inventory sql --local-history` over what it wrote.

use super::read_support::{TestResult, catalog, record};
use inventory_core::record::{Exclusions, Record};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{AssertSqlSafe, PgPool};
use std::{fs, path::Path, process::Output};
use tokio::process::Command;

const ACCOUNT: &str = "111111111111";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::Example::Kind0";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn snapshot_publishes_once_then_answers_as_of_queries() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = exercise(database.url()).await;
    database.finish().await?;
    result
}

async fn exercise(url: &str) -> TestResult {
    let pool = PgPool::connect(url).await?;
    let result = scenario(url, &pool).await;
    pool.close().await;
    result
}

async fn scenario(url: &str, pool: &PgPool) -> TestResult {
    let (registry, catalog_bytes) = catalog::registry(2, None)?;
    inventory_engine::inventory::postgres::schema::create_fresh(pool, &registry).await?;
    let table: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
        .bind(KIND)
        .fetch_one(pool)
        .await?;
    for id in ["kept", "deleted"] {
        insert(pool, &table, id, &record(id, 10)?).await?;
    }
    // More rows than one 1,000-row page, sorted after the two above, with
    // names long enough that `page_row_slice` also cuts a page short at its
    // 10 MiB byte budget (`truncated`, with a cursor to go on from).
    let bulk = record("z", 10)?;
    let hash = bulk.content_hash(&Exclusions::none())?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) SELECT $1,$2,$3,'z-'||lpad(n::text,4,'0'),repeat('n',12000),$4,10,20 FROM generate_series(1,1100) n",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(KIND)
    .bind(hash.as_bytes().as_slice())
    .execute(pool)
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{table}\"(account,region,id,content_hash,first_seen,last_changed,record) SELECT account,region,id,content_hash,first_seen,last_changed,$1 FROM inventory.resources WHERE id LIKE 'z-%'"
    )))
    .bind(bulk.as_bytes())
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES('s1',$1,'complete',30)",
    )
    .bind(scope_key(&[ACCOUNT, REGION, "example", "ListThings0"]))
    .execute(pool)
    .await?;

    // 1,500 more stored keys, child scopes of the same tuple: more than one
    // 1,000-key page of the paged scope read, folded into one entry.
    let parent = format!(
        "'\\x01'::bytea||{}||{}||{}||{}",
        field("$1"),
        field("$2"),
        field("'AWS::Example::Kind0'"),
        field("'parent-'||n")
    );
    insert_scopes(pool, "'ListThings0'", &parent, 1_500).await?;

    let files = tempfile::tempdir()?;
    let catalog_path = files.path().join("catalog");
    fs::write(&catalog_path, &catalog_bytes)?;
    let history = files.path().join("history");
    fs::create_dir(&history)?;
    set_private(&history)?;

    let first = snapshot(url, &catalog_path, &history).await?;
    check!(
        first.status.success(),
        "{}{}",
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr)
    );
    let first_line = String::from_utf8(first.stdout)?;
    let first_name = first_line
        .strip_prefix("published ")
        .and_then(|rest| rest.strip_suffix('\n'))
        .ok_or_else(|| anyhow::anyhow!("unexpected first run output {first_line:?}"))?
        .to_owned();
    check_eq!(names(&history)?, vec![first_name.clone()]);

    let second = snapshot(url, &catalog_path, &history).await?;
    check!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    check_eq!(String::from_utf8(second.stdout)?, "unchanged\n");
    check_eq!(names(&history)?, vec![first_name.clone()]);

    let other_catalog = files.path().join("other-catalog");
    fs::write(&other_catalog, catalog::registry(3, None)?.1)?;
    let refused = snapshot(url, &other_catalog, &history).await?;
    check_eq!(refused.status.code(), Some(3));
    check_eq!(String::from_utf8(refused.stdout)?, "refused catalog\n");
    check_eq!(names(&history)?, vec![first_name.clone()]);

    // Stand in for a publisher that is still running.
    #[cfg(unix)]
    let locked = {
        let directory = fs::File::open(&history)?;
        directory.try_lock()?;
        directory
    };
    #[cfg(windows)]
    let locked = std::os::windows::fs::OpenOptionsExt::share_mode(
        fs::OpenOptions::new().write(true).create(true).truncate(true),
        0,
    )
    .open(history.join(".snapshot-publish.lock"))?;
    let busy = snapshot(url, &catalog_path, &history).await?;
    drop(locked);
    #[cfg(windows)]
    fs::remove_file(history.join(".snapshot-publish.lock"))?;
    check_eq!(busy.status.code(), Some(4));
    check_eq!(String::from_utf8(busy.stdout)?, "busy\n");

    let missing = snapshot(url, &catalog_path, &files.path().join("missing")).await?;
    check_eq!(missing.status.code(), Some(1));
    check!(
        missing.stdout.is_empty(),
        "a failed publish printed a result"
    );
    check_eq!(names(&history)?, vec![first_name.clone()]);

    let first_ms = finished_ms(&first_name)?;
    let rows = query(&history, &catalog_path, first_ms).await?;
    check!(
        rows.contains("deleted") && rows.contains("kept") && rows.matches("verified").count() == 2,
        "first snapshot rows: {rows}"
    );

    sqlx::query("DELETE FROM inventory.resources WHERE id='deleted'")
        .execute(pool)
        .await?;
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM inventory.\"{table}\" WHERE id='deleted'"
    )))
    .execute(pool)
    .await?;
    let third = snapshot(url, &catalog_path, &history).await?;
    check!(
        third.status.success(),
        "{}",
        String::from_utf8_lossy(&third.stderr)
    );
    let third_line = String::from_utf8(third.stdout)?;
    check!(
        third_line.starts_with("published "),
        "unexpected third output {third_line:?}"
    );
    check_eq!(names(&history)?.len(), 2);

    let latest = query(&history, &catalog_path, i64::MAX / 2).await?;
    check!(
        latest.contains("kept") && !latest.contains("deleted") && latest.contains("verified"),
        "latest rows: {latest}"
    );
    let earlier = query(&history, &catalog_path, first_ms).await?;
    check!(
        earlier.contains("deleted"),
        "as-of rows lost the deleted resource: {earlier}"
    );

    // More tags than the reader returns for one resource: refuse, not drop.
    sqlx::query(
        "INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) SELECT $1,$2,$3,'kept','k'||n,'v' FROM generate_series(1,1001) n",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(KIND)
    .execute(pool)
    .await?;
    let tagged = snapshot(url, &catalog_path, &history).await?;
    check_eq!(tagged.status.code(), Some(3));
    check_eq!(String::from_utf8(tagged.stdout)?, "refused bounds\n");
    check_eq!(names(&history)?.len(), 2);

    // Without the tags, more than `MAX_SWEEP_COVERAGE` (4,096) distinct
    // (account, region, service, operation) entries refuse rather than drop.
    sqlx::query("DELETE FROM inventory.tags")
        .execute(pool)
        .await?;
    let unchanged = snapshot(url, &catalog_path, &history).await?;
    check_eq!(String::from_utf8(unchanged.stdout)?, "unchanged\n");
    insert_scopes(pool, "'ListMany'||n", "'\\x00'::bytea", 4_096).await?;
    let wide = snapshot(url, &catalog_path, &history).await?;
    check_eq!(wide.status.code(), Some(3));
    check_eq!(String::from_utf8(wide.stdout)?, "refused bounds\n");
    check_eq!(names(&history)?.len(), 2);
    Ok(())
}

/// One length-prefixed scope key field, as the engine encodes it.
fn field(text: &str) -> String {
    format!("(int4send(octet_length(({text})::text))||convert_to(({text})::text,'UTF8'))")
}

/// Inserts `count` complete scope outcomes keyed by `$1`, `$2`, service
/// `example`, `operation` and `tail`, for each `n` in 1..=count.
async fn insert_scopes(pool: &PgPool, operation: &str, tail: &str, count: u32) -> TestResult {
    let sql = format!(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) \
         SELECT 's1', {}||{}||{}||{}||{tail}, 'complete', 30 FROM generate_series(1,{count}) n",
        field("$1"),
        field("$2"),
        field("'example'"),
        field(operation),
    );
    sqlx::query(AssertSqlSafe(sql))
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(pool)
        .await?;
    Ok(())
}

async fn insert(pool: &PgPool, table: &str, id: &str, record: &Record) -> TestResult {
    let hash = record.content_hash(&Exclusions::none())?;
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,NULL,$5,10,20)",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(KIND)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .execute(pool)
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO inventory.\"{table}\"(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,$4,10,20,$5)"
    )))
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(id)
    .bind(hash.as_bytes().as_slice())
    .bind(record.as_bytes())
    .execute(pool)
    .await?;
    Ok(())
}

/// The stored scope key: four length-prefixed texts and a no-parent byte.
fn scope_key(parts: &[&str]) -> Vec<u8> {
    let mut key = Vec::new();
    for part in parts {
        key.extend(u32::try_from(part.len()).unwrap_or(u32::MAX).to_be_bytes());
        key.extend(part.as_bytes());
    }
    key.push(0);
    key
}

#[cfg(unix)]
fn set_private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn set_private(_: &Path) -> std::io::Result<()> {
    Ok(())
}

fn names(directory: &Path) -> std::io::Result<Vec<String>> {
    let mut names = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

fn finished_ms(name: &str) -> anyhow::Result<i64> {
    let digits = name
        .split_once('-')
        .map(|(digits, _)| digits)
        .ok_or_else(|| anyhow::anyhow!("snapshot name {name} has no time"))?;
    Ok(digits.parse()?)
}

async fn snapshot(url: &str, catalog: &Path, history: &Path) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env("SNAPSHOT_TEST_DATABASE_URL", url)
        .env("RUST_LOG", "off")
        .arg("snapshot")
        .args(["--database-env", "SNAPSHOT_TEST_DATABASE_URL", "--catalog"])
        .arg(catalog)
        .arg("--history-dir")
        .arg(history)
        .output()
        .await
}

async fn query(history: &Path, catalog: &Path, as_of_ms: i64) -> anyhow::Result<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env("RUST_LOG", "off")
        .args(["sql", "--local-history", "--history-dir"])
        .arg(history)
        .arg("--history-catalog")
        .arg(catalog)
        .args(["--as-of-local-ms", &as_of_ms.to_string()])
        .arg("SELECT id, confidence FROM resources ORDER BY id LIMIT 2")
        .output()
        .await?;
    check!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}
