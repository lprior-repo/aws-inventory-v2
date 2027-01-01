use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{error::Error, process::Command};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn cli(args: &[&str]) -> TestResult<std::process::Output> {
    Ok(Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(args)
        .env_clear()
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env("RUST_LOG", "off")
        .env("AWS_CONFIG_FILE", "/dev/null")
        .env("AWS_SHARED_CREDENTIALS_FILE", "/dev/null")
        .env("AWS_EC2_METADATA_DISABLED", "true")
        .output()?)
}

fn json(output: &std::process::Output) -> TestResult<Value> {
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[test]
fn list_and_show_named_sample_are_offline_and_explain_the_plan() -> TestResult {
    let listed = cli(&["query", "list"])?;
    if !listed.status.success() {
        return Err(format!(
            "query list failed: {}",
            String::from_utf8_lossy(&listed.stderr)
        )
        .into());
    }
    let listing = json(&listed)?;
    let queries = listing
        .get("queries")
        .and_then(Value::as_array)
        .ok_or("queries missing")?;
    if queries.len() != 102 {
        return Err(format!("expected 2 + 100 queries, got {}", queries.len()).into());
    }
    let first = queries.first().ok_or("first local query missing")?;
    let second = queries.get(1).ok_or("second local query missing")?;
    if first.get("id").and_then(Value::as_str) != Some("Q1")
        || first.get("name").and_then(Value::as_str) != Some("sample_resources")
        || first.get("requires_database") != Some(&serde_json::json!(false))
        || second.get("id").and_then(Value::as_str) != Some("Q2")
        || second.get("name").and_then(Value::as_str) != Some("sample_resource_locations")
    {
        return Err(format!("unexpected local catalog: {listing}").into());
    }
    let library = queries
        .iter()
        .find(|query| query.get("name").and_then(Value::as_str) == Some("ailib01.identifiers"))
        .ok_or("ailib01.identifiers missing from query list")?;
    if library.get("id").and_then(Value::as_str) != Some("Q11")
        || library.get("requires_database") != Some(&serde_json::json!(true))
        || library
            .get("library")
            .and_then(|value| value.get("subject"))
            .and_then(Value::as_str)
            != Some("Instances")
        || library
            .get("library")
            .and_then(|value| value.get("pack"))
            .and_then(Value::as_u64)
            != Some(1)
        || library
            .get("library")
            .and_then(|value| value.get("catalog_kind"))
            .and_then(Value::as_str)
            != Some("AWS::EC2::Instance")
        || library
            .get("library")
            .and_then(|value| value.get("question"))
            .and_then(Value::as_str)
            != Some("identifiers")
    {
        return Err(format!("unexpected library discovery metadata: {library}").into());
    }

    let shown = cli(&["query", "show", "Q1"])?;
    if !shown.status.success() {
        return Err(format!(
            "query show failed: {}",
            String::from_utf8_lossy(&shown.stderr)
        )
        .into());
    }
    let query = json(&shown)?;
    if query.get("id").and_then(Value::as_str) != Some("Q1")
        || query.get("name").and_then(Value::as_str) != Some("sample_resources")
        || query.get("required_relations") != Some(&serde_json::json!(vec!["resources"]))
        || query
            .get("plan_hash")
            .and_then(Value::as_str)
            .is_none_or(|hash| hash.len() != 64)
        || query.get("sql").and_then(Value::as_str) != Some("SELECT id FROM resources ORDER BY id")
    {
        return Err(format!("unexpected query definition: {query}").into());
    }

    let library_shown = cli(&["query", "show", "Q11"])?;
    if !library_shown.status.success() {
        return Err(format!(
            "query show Q11 failed: {}",
            String::from_utf8_lossy(&library_shown.stderr)
        )
        .into());
    }
    let library_query = json(&library_shown)?;
    if library_query.get("id").and_then(Value::as_str) != Some("Q11")
        || library_query.get("name").and_then(Value::as_str) != Some("ailib01.identifiers")
        || library_query
            .get("library")
            .and_then(|value| value.get("subject"))
            .and_then(Value::as_str)
            != Some("Instances")
        || library_query
            .get("library")
            .and_then(|value| value.get("catalog_kind"))
            .and_then(Value::as_str)
            != Some("AWS::EC2::Instance")
        || library_query
            .get("library")
            .and_then(|value| value.get("question"))
            .and_then(Value::as_str)
            != Some("identifiers")
        || library_query
            .get("plan_hash")
            .and_then(Value::as_str)
            .is_none_or(|hash| hash.len() != 64)
    {
        return Err(format!("unexpected library query show: {library_query}").into());
    }

    let resolved_second = cli(&["query", "show", "Q2"])?;
    let named_first = cli(&["query", "show", "sample_resources"])?;
    if !named_first.status.success() {
        return Err(format!(
            "query show by name failed: {}",
            String::from_utf8_lossy(&named_first.stderr)
        )
        .into());
    }
    let named_first_query = json(&named_first)?;
    if named_first_query.get("id").and_then(Value::as_str) != Some("Q1")
        || named_first_query.get("name").and_then(Value::as_str) != Some("sample_resources")
    {
        return Err(format!("unexpected query resolved by name: {named_first_query}").into());
    }
    if !resolved_second.status.success() {
        return Err(format!(
            "query show Q2 failed: {}",
            String::from_utf8_lossy(&resolved_second.stderr)
        )
        .into());
    }
    let second_query = json(&resolved_second)?;
    if second_query.get("id").and_then(Value::as_str) != Some("Q2")
        || second_query.get("name").and_then(Value::as_str) != Some("sample_resource_locations")
    {
        return Err(format!("unexpected second query definition: {second_query}").into());
    }
    if second_query.get("required_relations") != Some(&serde_json::json!(vec!["resources"]))
        || second_query
            .get("plan_hash")
            .and_then(Value::as_str)
            .is_none_or(|hash| hash.len() != 64)
        || second_query.get("sql").and_then(Value::as_str)
            != Some("SELECT id, region FROM resources ORDER BY id")
    {
        return Err(format!("unexpected second query plan: {second_query}").into());
    }
    Ok(())
}

#[test]
fn execute_returns_observed_identities_and_snapshot_provenance_without_provider_configuration()
-> TestResult {
    let output = cli(&["query", "execute", "Q1"])?;
    if !output.status.success() {
        return Err(format!(
            "query execution failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let locations = cli(&["query", "execute", "sample_resource_locations"])?;
    if !locations.status.success() {
        return Err(format!(
            "query execution Q2 failed: {}",
            String::from_utf8_lossy(&locations.stderr)
        )
        .into());
    }
    let locations_report = json(&locations)?;
    if locations_report.get("status").and_then(Value::as_str) != Some("complete")
        || locations_report
            .get("query")
            .and_then(|query| query.get("id"))
            .and_then(Value::as_str)
            != Some("Q2")
        || locations_report
            .get("provenance")
            .and_then(|provenance| provenance.get("revision_time_ms"))
            != Some(&serde_json::json!(1))
        || locations_report
            .get("provenance")
            .and_then(|provenance| provenance.get("catalog_digest"))
            .and_then(Value::as_str)
            != Some(
                hex_digest(
                    Sha256::digest(b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1")
                        .into(),
                )?
                .as_str(),
            )
        || locations_report.get("rows")
            != Some(&serde_json::json!([
                ["i-1", "us-east-1"],
                ["i-2", "us-east-1"]
            ]))
        || locations_report
            .get("provenance")
            .and_then(|provenance| provenance.get("revision_id"))
            .and_then(Value::as_str)
            != Some("sample-revision-1")
    {
        return Err(format!("unexpected location query result: {locations_report}").into());
    }
    if !output.status.success() {
        return Err(format!(
            "query execution failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let report = json(&output)?;
    let rows = report
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("rows missing")?;
    let ids: Vec<Option<&str>> = rows
        .iter()
        .map(|row| {
            row.as_array()
                .and_then(|values| values.first())
                .and_then(Value::as_str)
        })
        .collect();
    if report.get("status").and_then(Value::as_str) != Some("complete")
        || ids != [Some("i-1"), Some("i-2")]
        || report
            .get("provenance")
            .and_then(|provenance| provenance.get("revision_id"))
            .and_then(Value::as_str)
            != Some("sample-revision-1")
        || report
            .get("provenance")
            .and_then(|provenance| provenance.get("revision_time_ms"))
            != Some(&serde_json::json!(1))
        || report
            .get("provenance")
            .and_then(|provenance| provenance.get("catalog_digest"))
            .and_then(Value::as_str)
            != Some(
                hex_digest(
                    Sha256::digest(b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1")
                        .into(),
                )?
                .as_str(),
            )
    {
        return Err(format!("unexpected query result or provenance: {report}").into());
    }
    Ok(())
}

fn hex_digest(bytes: [u8; 32]) -> Result<String, std::fmt::Error> {
    let mut output = String::new();
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut output, "{byte:02x}")?;
    }
    Ok(output)
}

#[test]
fn unknown_or_malformed_ids_fail_nonzero_with_empty_stdout_before_any_connection() -> TestResult {
    for id in ["Q9", "Q4294967295", "not-a-query", "Q0", "Q01"] {
        for action in ["show", "execute"] {
            let output = cli(&["query", action, id])?;
            let stderr = String::from_utf8_lossy(&output.stderr);
            let expected_diagnostic = if id == "Q9" || id == "Q4294967295" {
                "unknown local query"
            } else if id == "not-a-query" {
                "unknown local query name"
            } else {
                "invalid syntax"
            };
            if output.status.success()
                || !output.stdout.is_empty()
                || !stderr.contains(expected_diagnostic)
            {
                return Err(format!(
                    "query {action} {id:?} must return {expected_diagnostic:?} without an output envelope; code={:?}, stdout={:?}, stderr={stderr:?}",
                    output.status.code(), output.stdout
                ).into());
            }
        }
    }
    let missing = cli(&["query", "show", "missing_sample"])?;
    if missing.status.success()
        || !missing.stdout.is_empty()
        || !String::from_utf8_lossy(&missing.stderr).contains("unknown local query name")
    {
        return Err(format!(
            "unknown query name must fail without output: code={:?}, stdout={:?}, stderr={:?}",
            missing.status.code(),
            missing.stdout,
            missing.stderr
        )
        .into());
    }
    let named = cli(&["query", "execute", "sample_resources"])?;
    if !named.status.success() {
        return Err(format!(
            "known query name failed: {}",
            String::from_utf8_lossy(&named.stderr)
        )
        .into());
    }
    let named_report = json(&named)?;
    if named_report
        .get("query")
        .and_then(|query| query.get("id"))
        .and_then(Value::as_str)
        != Some("Q1")
        || named_report.get("rows") != Some(&serde_json::json!([["i-1"], ["i-2"]]))
        || named_report
            .get("provenance")
            .and_then(|value| value.get("revision_id"))
            .and_then(Value::as_str)
            != Some("sample-revision-1")
    {
        return Err(format!("known name returned the wrong query result: {named_report}").into());
    }

    let missing_after_success = cli(&["query", "execute", "missing_sample"])?;
    if missing_after_success.status.success()
        || !missing_after_success.stdout.is_empty()
        || !String::from_utf8_lossy(&missing_after_success.stderr)
            .contains("unknown local query name")
    {
        return Err(format!("unknown query execution after success must fail without output: code={:?}, stdout={:?}, stderr={:?}", missing_after_success.status.code(), missing_after_success.stdout, missing_after_success.stderr).into());
    }
    let recovered = cli(&["query", "execute", "Q1"])?;
    if !recovered.status.success() {
        return Err(format!(
            "valid offline query did not recover after unknown-ID calls: {}",
            String::from_utf8_lossy(&recovered.stderr)
        )
        .into());
    }
    let report = json(&recovered)?;
    if report.get("status").and_then(Value::as_str) != Some("complete")
        || report.get("rows") != Some(&serde_json::json!([["i-1"], ["i-2"]]))
        || report
            .get("provenance")
            .and_then(|value| value.get("revision_id"))
            .and_then(Value::as_str)
            != Some("sample-revision-1")
        || report
            .get("provenance")
            .and_then(|value| value.get("revision_time_ms"))
            != Some(&serde_json::json!(1))
        || report
            .get("provenance")
            .and_then(|value| value.get("catalog_digest"))
            .and_then(Value::as_str)
            != Some(
                hex_digest(
                    Sha256::digest(b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1")
                        .into(),
                )?
                .as_str(),
            )
    {
        return Err(format!("valid offline query failed after unknown-ID calls: {report}").into());
    }
    Ok(())
}
