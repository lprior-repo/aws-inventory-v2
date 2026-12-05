use std::{collections::BTreeSet, path::Path, process::Output, time::Duration};

use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::fleet_e2e::{
    FIRST, SECOND, fixture,
    lifecycle::assertions::{self, Image},
    state::Session,
};

pub(super) async fn receipt(directory: &Path, output: &Output) -> Result<Value> {
    let stdout: Value = serde_json::from_slice(&output.stdout).with_context(|| {
        format!(
            "e2e stdout: {}; stderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })?;
    let report: Value = serde_json::from_slice(&file(&directory.join("e2e.json")).await?)?;
    ensure!(
        stdout == report,
        "published e2e receipt differs from actual CLI stdout"
    );
    ensure!(
        fixture::number(&report, "/version")? == 1,
        "e2e receipt version"
    );
    let invocation: Value =
        serde_json::from_slice(&file(&directory.join("invocation.json")).await?)?;
    ensure!(
        invocation.get("status").and_then(Value::as_str) == Some("running"),
        "initial invocation receipt was not retained"
    );
    ensure!(
        invocation.get("run_id") == report.get("run_id"),
        "receipt run identity changed"
    );
    checksums(directory, &report).await?;
    Ok(report)
}

pub(super) fn status(
    report: &Value,
    expected: &str,
    selected_accounts: u64,
    complete: bool,
    sql: bool,
    exported: bool,
) -> Result<()> {
    ensure!(
        report.get("status").and_then(Value::as_str) == Some(expected),
        "e2e status: {report}"
    );
    for (field, value) in [
        ("collection_complete", complete),
        ("sql_ready", sql),
        ("export_complete", exported),
    ] {
        ensure!(
            report.get(field) == Some(&Value::Bool(value)),
            "e2e {field}: {report}"
        );
    }
    ensure!(
        fixture::number(report, "/selected_accounts")? == selected_accounts,
        "e2e selected account count"
    );
    Ok(())
}

pub(super) async fn fleet_outcomes(
    directory: &Path,
    report: &Value,
    first: &str,
    second: &str,
) -> Result<()> {
    let receipt = report
        .get("fleet_report")
        .context("missing fleet report receipt")?;
    ensure!(
        text(receipt, "file")? == "fleet.json",
        "missing fleet report"
    );
    let fleet: Value = serde_json::from_slice(&file(&directory.join("fleet.json")).await?)?;
    ensure!(
        fleet.get("complete") == Some(&Value::Bool(first == "complete" && second == "complete")),
        "fleet report completion disagrees with account outcomes: expected first={first}, second={second}, fleet={fleet}"
    );
    let accounts = fleet
        .get("accounts")
        .and_then(Value::as_array)
        .context("fleet accounts")?;
    ensure!(accounts.len() == 2, "fleet report has unexpected accounts");
    ensure!(
        fixture::outcome(&fleet, FIRST)? == first,
        "wrong first account outcome: expected={first}, fleet={fleet}"
    );
    ensure!(
        fixture::outcome(&fleet, SECOND)? == second,
        "wrong second account outcome: expected={second}, fleet={fleet}"
    );
    Ok(())
}

pub(super) async fn exports(
    session: &Session,
    directory: &Path,
    report: &Value,
    image: Image,
) -> Result<()> {
    let checks = report
        .get("account_checks")
        .and_then(Value::as_array)
        .context("e2e account checks")?;
    ensure!(
        checks.len() == 2,
        "e2e did not probe every selected account"
    );
    let mut checked = BTreeSet::new();
    for check in checks {
        let account = text(check, "account")?;
        ensure!(
            matches!(account, FIRST | SECOND) && checked.insert(account),
            "unexpected or repeated account check"
        );
        ensure!(
            check.get("readable") == Some(&Value::Bool(true)),
            "account is not SQL-readable"
        );
        ensure!(
            fixture::number(check, "/sample_rows")? == 1
                && check.get("has_more") == Some(&Value::Bool(true)),
            "bounded SQL readiness probe changed shape"
        );
    }
    let exports = report
        .get("exports")
        .and_then(Value::as_array)
        .context("e2e exports")?;
    ensure!(exports.len() == 2, "e2e did not export every account");
    let mut exported = BTreeSet::new();
    for receipt in exports {
        let account = text(receipt, "account")?;
        ensure!(
            checked.contains(account) && exported.insert(account),
            "export escaped selected accounts or repeated one"
        );
        let expected_path = format!("exports/{account}.jsonl");
        ensure!(
            text(receipt, "file")? == expected_path,
            "export publication path"
        );
        ensure!(
            receipt.get("catalog_digest") == report.get("catalog_digest"),
            "export catalog does not match collection"
        );
        assertions::artifact(
            session,
            account,
            &directory.join(expected_path),
            receipt,
            image,
        )
        .await?;
    }
    Ok(())
}

pub(super) fn timings(report: &Value, wall: Duration) -> Result<()> {
    let durable = fixture::number(report, "/phases/durable_collection_elapsed_ms")?;
    let ready = fixture::number(report, "/phases/time_until_sql_ready_ms")?;
    let total = fixture::number(report, "/phases/total_ms")?;
    ensure!(
        durable <= ready && ready <= total,
        "SQL readiness preceded durable collection or exceeded total: {report}"
    );
    ensure!(
        u128::from(total) <= wall.as_millis(),
        "command-body clock exceeded actual spawn-to-exit clock"
    );
    for field in [
        "prepare_ms",
        "store_open_ms",
        "collect_ms",
        "writer_drain_ms",
        "store_close_ms",
        "analyze_ms",
        "read_probe_ms",
        "export_ms",
    ] {
        ensure!(
            fixture::number(report, &format!("/phases/{field}"))? <= total,
            "phase {field} exceeds invocation clock"
        );
    }
    Ok(())
}

async fn checksums(directory: &Path, report: &Value) -> Result<()> {
    let mut expected = BTreeSet::from(["e2e.json".to_owned()]);
    if let Some(fleet) = report.get("fleet_report").filter(|value| !value.is_null()) {
        let name = text(fleet, "file")?;
        ensure!(name == "fleet.json", "unexpected fleet report path");
        let bytes = file(&directory.join(name)).await?;
        ensure!(
            text(fleet, "sha256")? == hash(&bytes)
                && fixture::number(fleet, "/bytes")? == u64::try_from(bytes.len())?,
            "fleet receipt does not match bytes"
        );
        expected.insert(name.to_owned());
    }
    for export in report
        .get("exports")
        .and_then(Value::as_array)
        .context("e2e exports")?
    {
        let account = text(export, "account")?;
        ensure!(
            matches!(account, FIRST | SECOND),
            "unexpected checksum account"
        );
        let name = text(export, "file")?;
        ensure!(
            name == format!("exports/{account}.jsonl") && expected.insert(name.to_owned()),
            "invalid/repeated export checksum path"
        );
    }
    let content = file(&directory.join("checksums.sha256")).await?;
    for line in std::str::from_utf8(&content)?.lines() {
        let (digest, name) = line.split_once("  ").context("checksum format")?;
        ensure!(
            expected.remove(name),
            "unknown, repeated, or escaping checksum path"
        );
        ensure!(
            digest == hash(&file(&directory.join(name)).await?),
            "published checksum mismatch for {name}"
        );
    }
    ensure!(
        expected.is_empty(),
        "published checksum inventory is incomplete"
    );
    Ok(())
}

async fn file(path: &Path) -> Result<Vec<u8>> {
    Ok(fixture::bounded_output(tokio::fs::File::open(path).await?).await?)
}

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .with_context(|| format!("e2e field {field}"))
}

fn hash(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}
