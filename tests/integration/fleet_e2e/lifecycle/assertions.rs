use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use base16ct::lower::encode_string as hex;
use inventory_core::record::{MapRef, ValueRef};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::fleet_e2e::{FIRST, SECOND, catalog, fixture::number, peer, read, state::Session};

pub(crate) type Checkpoint = (String, Option<Vec<u8>>, i64, i64, i64, i64);
type CheckpointRow = (Vec<u8>, String, Option<Vec<u8>>, i64, i64, i64, i64);

pub(crate) fn exact_resume(script: &peer::Script) -> Result<()> {
    let history = script.history()?;
    let recovered = history
        .iter()
        .filter(|attempt| {
            attempt.phase == peer::Phase::Recovered
                && attempt.account == FIRST
                && attempt.operation == "DescribeInstances"
        })
        .collect::<Vec<_>>();
    ensure!(
        recovered.len() == 1
            && recovered
                .first()
                .is_some_and(|attempt| attempt.page == Some(1) && attempt.status == 200),
        "recovery restarted or skipped the committed cursor"
    );
    Ok(())
}

pub(crate) async fn checkpoint(session: &Session) -> Result<Checkpoint> {
    let rows: Vec<CheckpointRow> = sqlx::query_as(
        "SELECT w.scope_key,s.sweep_id,w.token,w.state,w.generation,w.lease_until,s.completed FROM inventory.sweeps s JOIN inventory.work_queue w USING(sweep_id) WHERE s.account=$1 ORDER BY s.started_at DESC,s.sweep_id DESC",
    )
    .bind(FIRST)
    .fetch_all(&session.pool)
    .await?;
    let (_, sweep, token, state, generation, lease_until, completed) = rows
        .into_iter()
        .find(|(scope, ..)| {
            scope
                .windows(b"DescribeInstances".len())
                .any(|part| part == b"DescribeInstances")
        })
        .context("DescribeInstances checkpoint row missing")?;
    Ok((sweep, token, state, generation, lease_until, completed))
}

pub(crate) async fn leased_prefix(session: &Session) -> Result<Checkpoint> {
    for _ in 0..400 {
        let current = checkpoint(session).await?;
        if current.1.is_some() && current.2 == 1 && current.4 > 0 && current.5 == 0 {
            return Ok(current);
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    anyhow::bail!("blocked continuation never reached a durable leased prefix")
}

pub(crate) async fn sibling_completed(session: &Session) -> Result<()> {
    for _ in 0..2_000 {
        let completed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.sweeps WHERE account=$1 AND completed=1",
        )
        .bind(SECOND)
        .fetch_one(&session.pool)
        .await?;
        if completed == 2 {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    anyhow::bail!("healthy sibling did not complete while the other continuation was gated")
}

#[derive(Clone, Copy)]
pub(crate) enum Image {
    Original,
    Changed,
    Removed,
}

impl Image {
    fn rows(self, account: &str) -> usize {
        if account == FIRST && matches!(self, Self::Removed) {
            5
        } else {
            6
        }
    }

    fn value(self, account: &str, id: &str) -> String {
        if account == FIRST && id == super::CHANGED_INSTANCE_ID && !matches!(self, Self::Original) {
            "t3.small".to_owned()
        } else {
            "t3.micro".to_owned()
        }
    }
}

pub(crate) async fn settled(session: &Session, first_complete: bool) -> Result<Vec<String>> {
    let mut sweeps = Vec::new();
    for account in [FIRST, SECOND] {
        let (sweep, completed): (String, i64) = sqlx::query_as(
            "SELECT sweep_id,completed FROM inventory.sweeps WHERE account=$1 ORDER BY started_at DESC,sweep_id DESC LIMIT 1",
        ).bind(account).fetch_one(&session.pool).await?;
        let expected_complete = account != FIRST || first_complete;
        ensure!(
            completed == i64::from(expected_complete),
            "{account} completion marker differs from terminal result"
        );
        let (pending, leased): (i64, i64) = sqlx::query_as(
            "SELECT count(*) FILTER(WHERE state<>2),count(*) FILTER(WHERE lease_until<>0) FROM inventory.work_queue WHERE sweep_id=$1",
        ).bind(&sweep).fetch_one(&session.pool).await?;
        ensure!(
            pending == 0 && leased == 0,
            "terminal report preceded durable queue settlement for {account}"
        );
        let (scopes, complete): (i64, i64) = sqlx::query_as(
            "SELECT count(*),count(*) FILTER(WHERE outcome='complete') FROM inventory.scope_outcomes WHERE sweep_id=$1",
        ).bind(&sweep).fetch_one(&session.pool).await?;
        ensure!(
            scopes > 0 && (complete == scopes) == expected_complete,
            "terminal scope authority differs from report for {account}: {complete} complete of {scopes} scopes"
        );
        sweeps.push(sweep);
    }
    session.no_live_leases().await?;
    Ok(sweeps)
}

pub(crate) async fn missing(session: &Session) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT missing_complete FROM inventory.resource_scopes WHERE account=$1 AND region=$2 AND kind=$3 AND id='i-00000005'",
    )
    .bind(FIRST)
    .bind(crate::fleet_e2e::REGION)
    .bind(catalog::KIND)
    .fetch_optional(&session.pool)
    .await?)
}

pub(crate) async fn sql_state(session: &Session, image: Image) -> Result<()> {
    sql_state_with_buckets(session, image, 6).await
}

pub(crate) async fn sql_state_with_buckets(
    session: &Session,
    image: Image,
    expected_buckets: i64,
) -> Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources WHERE kind=$1")
        .bind(catalog::KIND)
        .fetch_one(&session.pool)
        .await?;
    let expected = image
        .rows(FIRST)
        .checked_add(image.rows(SECOND))
        .context("fixture row sum")?;
    ensure!(
        count == i64::try_from(expected)?,
        "native global row count differs from exact fixture image"
    );
    for account in [FIRST, SECOND] {
        let records = records(session, account).await?;
        ensure!(
            records.len() == image.rows(account),
            "native rows missing or duplicated for {account}: expected {}, got {}, ids={:?}",
            image.rows(account),
            records.len(),
            records
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>()
        );
        ensure!(
            session.bucket_rows(account).await? == expected_buckets,
            "S3 bucket rows differ from the selected fixture roots for {account}"
        );
        for (ordinal, row) in records.iter().enumerate() {
            ensure!(
                row.id == format!("i-{ordinal:08x}"),
                "unexpected resource identity for {account}"
            );
            verify_record(&row.record, account, &row.id, image)?;
        }
    }
    Ok(())
}

pub(super) async fn native_exports(session: &Session, image: Image, label: &str) -> Result<()> {
    for account in [FIRST, SECOND] {
        let records = records(session, account).await?;
        headers(session, account, &records).await?;
        exported(session, account, &records, image, label).await?;
    }
    Ok(())
}

struct Stored {
    id: String,
    hash: Vec<u8>,
    first_seen: i64,
    last_changed: i64,
    record: Vec<u8>,
}

type StoredRow = (String, Vec<u8>, i64, i64, Vec<u8>);

async fn records(session: &Session, account: &str) -> Result<Vec<Stored>> {
    let table: String = sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
        .bind(catalog::KIND)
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
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT id,content_hash,first_seen,last_changed,record FROM inventory.\"",
    );
    query
        .push(&table)
        .push("\" WHERE account=")
        .push_bind(account)
        .push(" AND region=")
        .push_bind(crate::fleet_e2e::REGION)
        .push(" ORDER BY id LIMIT 32");
    let rows: Vec<StoredRow> = query.build_query_as().fetch_all(&session.pool).await?;
    Ok(rows
        .into_iter()
        .map(|(id, hash, first_seen, last_changed, record)| Stored {
            id,
            hash,
            first_seen,
            last_changed,
            record,
        })
        .collect())
}

async fn headers(session: &Session, account: &str, expected: &[Stored]) -> Result<()> {
    let mut after: Option<String> = None;
    let mut found = BTreeSet::new();
    for _ in 0..8 {
        let mut args = vec![
            "page",
            "--account",
            account,
            "--region",
            crate::fleet_e2e::REGION,
            "--kind",
            catalog::KIND,
            "--page-rows",
            "2",
        ];
        if let Some(cursor) = &after {
            args.extend(["--after", cursor]);
        }
        let (success, bytes) = read::command(session.database.url(), &args).await?;
        ensure!(success, "native page CLI failed for {account}");
        let page = crate::decode_report(&bytes)?;
        let rows = page
            .get("rows")
            .and_then(Value::as_array)
            .context("native header page rows")?;
        ensure!(rows.len() <= 2, "native header page exceeded limit");
        for row in rows {
            let id = text(row, "id")?;
            let stored = expected
                .iter()
                .find(|stored| stored.id == id)
                .context("unexpected native header ID")?;
            verify_header(row, account, stored)?;
            ensure!(found.insert(id.to_owned()), "duplicate native header");
        }
        after = page.get("next").and_then(Value::as_str).map(str::to_owned);
        if after.is_none() {
            break;
        }
    }
    ensure!(
        after.is_none() && found.len() == expected.len(),
        "native keyset traversal was incomplete"
    );
    Ok(())
}

async fn exported(
    session: &Session,
    account: &str,
    expected: &[Stored],
    image: Image,
    label: &str,
) -> Result<()> {
    let path = session
        .fixture
        .root
        .path()
        .join(format!("{label}-{account}.cborseq"));
    let args = [
        "export",
        "--account",
        account,
        "--region",
        crate::fleet_e2e::REGION,
        "--kind",
        catalog::KIND,
        "--output",
        path.to_str().context("export path")?,
        "--mode",
        "snapshot",
        "--projection",
        "records",
        "--page-rows",
        "2",
    ];
    let (success, bytes) = read::command(session.database.url(), &args).await?;
    ensure!(success, "native record export failed for {account}");
    let summary = crate::decode_report(&bytes)?;
    let content = tokio::fs::read(&path).await?;
    verify_export(account, expected, image, &summary, &content)
}

pub(crate) async fn artifact(
    session: &Session,
    account: &str,
    path: &std::path::Path,
    summary: &Value,
    image: Image,
) -> Result<()> {
    let content = tokio::fs::read(path).await?;
    read::verify_account_export(session, account, summary, &content).await?;
    verify_account_ec2_records(session, account, image, &content).await
}

async fn verify_account_ec2_records(
    session: &Session,
    account: &str,
    image: Image,
    content: &[u8],
) -> Result<()> {
    let expected = records(session, account).await?;
    let lines = decode_sequence(content)?;
    let records = lines.iter().skip(1);
    let mut found = BTreeSet::new();
    for line in records {
        if text(line, "kind")? != catalog::KIND {
            continue;
        }
        let id = text(line, "id")?;
        let stored = expected
            .iter()
            .find(|row| row.id == id)
            .context("account export missing EC2 identity")?;
        let record = decode_hex(text(line, "record_cbor_hex")?)?;
        verify_record(&record, account, id, image)?;
        ensure!(
            record == stored.record,
            "account export EC2 record mismatch"
        );
        ensure!(
            found.insert(id.to_owned()),
            "duplicate EC2 account export row"
        );
    }
    ensure!(
        found.len() == expected.len(),
        "account export omitted EC2 rows"
    );
    Ok(())
}

fn verify_export(
    account: &str,
    expected: &[Stored],
    image: Image,
    summary: &Value,
    content: &[u8],
) -> Result<()> {
    ensure!(content.len() <= 65_536, "fixture export exceeded bound");
    ensure!(
        number(summary, "/rows")? == u64::try_from(expected.len())?,
        "export rows differ from SQL"
    );
    ensure!(
        number(summary, "/bytes")? == u64::try_from(content.len())?,
        "export byte count differs from file"
    );
    ensure!(
        text(summary, "sha256")? == hex(&Sha256::digest(content)),
        "export SHA-256 mismatch"
    );
    let lines = decode_sequence(content)?;
    let header = lines.first().context("export header missing")?;
    ensure!(
        text(header, "artifact")? == "aws-inventory.native-export"
            && text(header, "mode")? == "snapshot"
            && header.get("version").and_then(Value::as_u64) == Some(2),
        "export artifact contract"
    );
    let mut found = BTreeMap::new();
    for line in lines.iter().skip(1) {
        let id = text(line, "id")?;
        let stored = expected
            .iter()
            .find(|row| row.id == id)
            .context("export includes unexpected identity")?;
        verify_header(line, account, stored)?;
        let record = decode_hex(text(line, "record_cbor_hex")?)?;
        ensure!(
            record == stored.record,
            "export record differs from native per-kind SQL"
        );
        verify_record(&record, account, id, image)?;
        ensure!(found.insert(id, ()).is_none(), "duplicate exported record");
    }
    ensure!(
        found.len() == expected.len(),
        "snapshot export omitted records"
    );
    Ok(())
}

fn decode_sequence(content: &[u8]) -> Result<Vec<Value>> {
    let mut cursor = std::io::Cursor::new(content);
    let length = u64::try_from(content.len())?;
    let mut values = Vec::new();
    while cursor.position() < length {
        values.push(ciborium::from_reader(&mut cursor)?);
    }
    ensure!(
        cursor.position() == length,
        "CBOR sequence has trailing bytes"
    );
    Ok(values)
}

fn verify_header(row: &Value, account: &str, stored: &Stored) -> Result<()> {
    ensure!(
        text(row, "account")? == account && text(row, "region")? == crate::fleet_e2e::REGION,
        "native query crossed account/region"
    );
    ensure!(
        text(row, "kind")? == catalog::KIND && text(row, "id")? == stored.id,
        "native key mismatch"
    );
    ensure!(
        text(row, "content_hash")? == hex(&stored.hash),
        "native content hash mismatch"
    );
    ensure!(
        row.get("first_seen_ms").and_then(Value::as_i64) == Some(stored.first_seen),
        "native first-seen mismatch"
    );
    ensure!(
        row.get("last_changed_ms").and_then(Value::as_i64) == Some(stored.last_changed),
        "native last-changed mismatch"
    );
    Ok(())
}

pub(crate) fn verify_record(bytes: &[u8], account: &str, id: &str, image: Image) -> Result<()> {
    let record = MapRef::from_bytes(bytes)?;
    ensure!(
        matches!(record.get_field(catalog::field("InstanceId")?)?, Some(ValueRef::Text(value)) if value == id),
        "record identity differs from native key"
    );
    let expected = image.value(account, id);
    ensure!(
        matches!(record.get_field(catalog::field("InstanceType")?)?, Some(ValueRef::Text(value)) if value == expected),
        "record payload differs from fixture phase for {account}/{id}"
    );
    Ok(())
}

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .with_context(|| format!("missing export field {field}"))
}

fn decode_hex(value: &str) -> Result<Vec<u8>> {
    ensure!(
        value.len() <= 65_536 && value.len().is_multiple_of(2),
        "export record hex bounds"
    );
    base16ct::mixed::decode_vec(value).context("invalid export record hex")
}

#[test]
fn export_hex_checks_encoding_and_record_bounds() -> Result<()> {
    ensure!(decode_hex("00aAFF")? == [0, 170, 255]);
    ensure!(decode_hex(&"ab".repeat(32_768))?.len() == 32_768);
    for invalid in ["abc", "+1", "zz", "é", &"00".repeat(32_769)] {
        ensure!(decode_hex(invalid).is_err());
    }
    Ok(())
}
