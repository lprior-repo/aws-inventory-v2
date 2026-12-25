use super::*;
use sha2::Digest;
use sqlx::Row;
use std::{collections::BTreeSet, process::Stdio};
use tokio::process::Command;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn native_reader_cli_paginates_and_exports_the_actual_collected_database() -> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let collected = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(collected.code == Some(0), "fixture collection failed");
        let expected = account_rows(&session, FIRST).await?;
        ensure!(expected.len() == 12, "fixture account rows");
        ensure!(
            expected
                .iter()
                .filter(|row| row.kind == catalog::KIND && row.region == REGION)
                .count()
                == 6
                && expected
                    .iter()
                    .filter(|row| row.kind == catalog::BUCKET_KIND && row.region == "global")
                    .count()
                    == 6,
            "fixture account roots"
        );
        verify_query_file(&session).await?;
        let mut after: Option<String> = None;
        let mut first_cursor = None;
        let mut keys = BTreeSet::new();
        for _ in 0..16 {
            let mut args = vec!["page", "--account", FIRST, "--page-rows", "2"];
            if let Some(cursor) = &after {
                args.extend(["--after", cursor]);
            }
            let (success, bytes) = command(session.database.url(), &args).await?;
            ensure!(success, "reader page failed");
            let page = crate::decode_report(&bytes)?;
            let rows = page
                .get("rows")
                .and_then(Value::as_array)
                .context("page rows")?;
            ensure!(rows.len() <= 2, "reader ignored page budget");
            for row in rows {
                ensure!(
                    row.get("account").and_then(Value::as_str) == Some(FIRST),
                    "account filter escaped"
                );
                let key = (
                    row.get("kind")
                        .and_then(Value::as_str)
                        .context("resource kind")?
                        .to_owned(),
                    row.get("region")
                        .and_then(Value::as_str)
                        .context("resource region")?
                        .to_owned(),
                    row.get("id")
                        .and_then(Value::as_str)
                        .context("resource ID")?
                        .to_owned(),
                );
                ensure!(keys.insert(key), "duplicate keyset row");
            }
            after = page.get("next").and_then(Value::as_str).map(str::to_owned);
            if first_cursor.is_none() {
                first_cursor = after.clone();
            }
            if after.is_none() {
                break;
            }
        }
        ensure!(
            after.is_none()
                && keys
                    == expected
                        .iter()
                        .map(|row| (row.kind.clone(), row.region.clone(), row.id.clone()))
                        .collect(),
            "keyset traversal missing rows or continuation"
        );
        let (accepted, _) = command(
            session.database.url(),
            &[
                "page",
                "--account",
                SECOND,
                "--after",
                first_cursor.as_deref().context("first continuation")?,
            ],
        )
        .await?;
        ensure!(
            !accepted,
            "cursor accepted across a different query contract"
        );
        let output = session.fixture.root.path().join("records.cborseq");
        let path = output.to_str().context("export path")?;
        let args = [
            "export",
            "--account",
            FIRST,
            "--output",
            path,
            "--mode",
            "snapshot",
            "--projection",
            "records",
            "--page-rows",
            "2",
        ];
        let (success, bytes) = command(session.database.url(), &args).await?;
        ensure!(success, "reader record export failed");
        let summary = crate::decode_report(&bytes)?;
        ensure!(number(&summary, "/rows")? == 12, "export row count");
        let content = tokio::fs::read(&output).await?;
        verify_export(FIRST, &content, &expected, &summary)?;
        let digest = sha2::Sha256::digest(&content)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        ensure!(
            summary.get("sha256").and_then(Value::as_str) == Some(digest.as_str()),
            "export digest"
        );
        let (overwrote, _) = command(session.database.url(), &args).await?;
        ensure!(
            !overwrote && tokio::fs::read(&output).await? == content,
            "existing export was overwritten"
        );
        Ok(())
    }
    .await;
    session.finish(result).await
}

struct Expected {
    kind: String,
    region: String,
    id: String,
    hash: Vec<u8>,
    first_seen: i64,
    last_changed: i64,
    record: Vec<u8>,
}

async fn account_rows(session: &Session, account: &str) -> Result<Vec<Expected>> {
    let rows = sqlx::query(
        "SELECT region,kind,id,content_hash,first_seen,last_changed FROM inventory.resources WHERE account=$1 ORDER BY region,kind,id",
    )
    .bind(account)
    .fetch_all(&session.pool)
    .await?;
    let mut expected = Vec::with_capacity(rows.len());
    for row in rows {
        let kind: String = row.try_get("kind")?;
        let table: String =
            sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
                .bind(&kind)
                .fetch_one(&session.pool)
                .await?;
        ensure!(
            !table.is_empty()
                && table.len() <= 63
                && table
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "unsafe native fixture table name"
        );
        let region: String = row.try_get("region")?;
        let id: String = row.try_get("id")?;
        let mut detail =
            sqlx::QueryBuilder::<sqlx::Postgres>::new("SELECT record FROM inventory.\"");
        detail
            .push(&table)
            .push("\" WHERE account=")
            .push_bind(account)
            .push(" AND region=")
            .push_bind(&region)
            .push(" AND id=")
            .push_bind(&id);
        let record: Vec<u8> = detail.build_query_scalar().fetch_one(&session.pool).await?;
        expected.push(Expected {
            kind,
            region,
            id,
            hash: row.try_get("content_hash")?,
            first_seen: row.try_get("first_seen")?,
            last_changed: row.try_get("last_changed")?,
            record,
        });
    }
    Ok(expected)
}

pub(crate) async fn verify_account_export(
    session: &Session,
    account: &str,
    summary: &Value,
    content: &[u8],
) -> Result<()> {
    let expected = account_rows(session, account).await?;
    verify_export(account, content, &expected, summary)
}

fn verify_export(
    account: &str,
    content: &[u8],
    expected: &[Expected],
    summary: &Value,
) -> Result<()> {
    ensure!(content.len() <= 65_536, "fixture export exceeded bound");
    ensure!(
        number(summary, "/rows")? == u64::try_from(expected.len())?,
        "account export rows differ from SQL"
    );
    ensure!(
        number(summary, "/bytes")? == u64::try_from(content.len())?,
        "account export byte count differs from file"
    );
    ensure!(
        summary.get("sha256").and_then(Value::as_str)
            == Some(hex(&sha2::Sha256::digest(content)).as_str()),
        "account export SHA-256 mismatch"
    );
    let items = export_items(content)?;
    let header = items.first().context("export header missing")?;
    ensure!(
        text(header, "artifact")? == "aws-inventory.native-export"
            && text(header, "mode")? == "snapshot"
            && text(header, "projection")? == "records",
        "export artifact contract"
    );
    let query = header.get("query").context("export query")?;
    ensure!(
        query.get("account").and_then(Value::as_str) == Some(account)
            && query.get("region").is_some_and(Value::is_null)
            && query.get("kind").is_some_and(Value::is_null),
        "export query scope"
    );
    ensure!(
        items.len().checked_sub(1) == Some(expected.len()),
        "account export line count"
    );
    let mut found = BTreeSet::new();
    for line in items.iter().skip(1) {
        let key = (
            line.get("kind")
                .and_then(Value::as_str)
                .context("export kind")?,
            line.get("region")
                .and_then(Value::as_str)
                .context("export region")?,
            line.get("id")
                .and_then(Value::as_str)
                .context("export id")?,
        );
        let row = expected
            .iter()
            .find(|row| (row.kind.as_str(), row.region.as_str(), row.id.as_str()) == key)
            .context("export includes unexpected account row")?;
        ensure!(
            line.get("account").and_then(Value::as_str) == Some(account),
            "export account escaped"
        );
        ensure!(
            line.get("content_hash").and_then(Value::as_str) == Some(hex(&row.hash).as_str()),
            "export hash mismatch"
        );
        ensure!(
            line.get("first_seen_ms").and_then(Value::as_i64) == Some(row.first_seen),
            "export first-seen mismatch"
        );
        ensure!(
            line.get("last_changed_ms").and_then(Value::as_i64) == Some(row.last_changed),
            "export last-changed mismatch"
        );
        ensure!(
            decode_hex(
                line.get("record_cbor_hex")
                    .and_then(Value::as_str)
                    .context("export record")?
            )? == row.record,
            "export record mismatch"
        );
        ensure!(found.insert(key), "duplicate account export row");
    }
    ensure!(found.len() == expected.len(), "account export omitted rows");
    Ok(())
}

fn export_items(mut content: &[u8]) -> Result<Vec<Value>> {
    let mut items = Vec::new();
    while !content.is_empty() {
        items.push(ciborium::from_reader(&mut content)?);
    }
    Ok(items)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .with_context(|| format!("missing export field {field}"))
}

fn decode_hex(value: &str) -> Result<Vec<u8>> {
    ensure!(value.len().is_multiple_of(2), "odd export hex");
    Ok(value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap_or(""), 16))
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

async fn verify_query_file(session: &Session) -> Result<()> {
    let path = session.fixture.root.path().join("filter.toml");
    let name = path.to_str().context("query path")?;
    let args = ["page", "--query-file", name];
    let database = session.database.url();
    let mut query = format!("account = '{FIRST}'\nregion = 'global'\n#").into_bytes();
    query.resize(65_536, b'x');
    tokio::fs::write(&path, &query).await?;
    let (success, bytes) = command(database, &args).await?;
    ensure!(success, "64 KiB TOML query rejected");
    let report = crate::decode_report(&bytes)?;
    let rows = report
        .get("rows")
        .and_then(Value::as_array)
        .context("filtered rows")?;
    ensure!(
        rows.len() == 6
            && rows.iter().all(
                |row| row.get("account").and_then(Value::as_str) == Some(FIRST)
                    && row.get("region").and_then(Value::as_str) == Some("global")
                    && row.get("kind").and_then(Value::as_str) == Some(catalog::BUCKET_KIND)
            ),
        "TOML query did not isolate the six global buckets"
    );
    let (success, bytes) = command(
        database,
        &["page", "--query-file", name, "--account", FIRST],
    )
    .await?;
    ensure!(
        !success && bytes.is_empty(),
        "mixed query sources published a page"
    );
    query.push(b'x');
    for invalid in [
        query.as_slice(),
        b"account = [",
        b"unknown = 1",
        b"#\xff",
        br#"{"region":"global"}"#,
    ] {
        tokio::fs::write(&path, invalid).await?;
        let (success, bytes) = command(database, &args).await?;
        ensure!(
            !success && bytes.is_empty(),
            "invalid query published a page"
        );
    }
    Ok(())
}

pub(super) async fn command(database: &str, args: &[&str]) -> Result<(bool, Vec<u8>)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env_clear()
        // Winsock and the system resolver need SystemRoot on Windows.
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env("INVENTORY_READER_DATABASE_URL", database)
        .arg("read")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().context("reader stdout")?;
    let stderr = child.stderr.take().context("reader stderr")?;
    let result = tokio::time::timeout(DEADLINE, async {
        tokio::try_join!(
            child.wait(),
            fixture::bounded_output(stdout),
            fixture::bounded_output(stderr)
        )
    })
    .await;
    match result {
        Ok(Ok((status, stdout, _))) => Ok((status.success(), stdout)),
        other => {
            child.kill().await.context("reaping reader CLI")?;
            match other {
                Ok(Err(error)) => Err(error.into()),
                Err(error) => Err(error.into()),
                Ok(Ok(_)) => anyhow::bail!("unreachable reader child state"),
            }
        }
    }
}
