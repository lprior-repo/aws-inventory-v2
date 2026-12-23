use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};

use super::read_support::{Fixture, TestResult};

/// Sends each frame after the reply to the one before, then closes stdin: the
/// server runs one request at a time, and stops at end of input without
/// answering a request still running.
fn invoke(url: &str, frames: &[&str]) -> TestResult<std::process::Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["mcp", "--database-env", "INVENTORY_READER_DATABASE_URL"])
        .env("INVENTORY_READER_DATABASE_URL", url)
        .env("RUST_LOG", "off")
        .env_remove("AWS_ACCESS_KEY_ID")
        .env_remove("AWS_SECRET_ACCESS_KEY")
        .env_remove("AWS_SESSION_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or("MCP stdin unavailable")?;
    let mut replies = BufReader::new(child.stdout.take().ok_or("MCP stdout unavailable")?);
    let mut stdout = Vec::new();
    for frame in frames {
        input.write_all(frame.as_bytes())?;
        input.write_all(b"\n")?;
        if replies.read_until(b'\n', &mut stdout)? == 0 {
            break;
        }
    }
    drop(input);
    replies.read_to_end(&mut stdout)?;
    let output = child.wait_with_output()?;
    Ok(std::process::Output { stdout, ..output })
}

fn response_lines(output: &std::process::Output) -> TestResult<Vec<Value>> {
    output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(serde_json::from_slice)
        .collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn tool_payload(response: &Value) -> TestResult<Value> {
    let text = response
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .ok_or("missing MCP tool text")?;
    Ok(serde_json::from_str(text)?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn local_mcp_returns_evidence_then_rejects_and_recovers_without_stale_success() -> TestResult
{
    let fixture = Fixture::new().await?;
    let result = exercise(&fixture).await;
    fixture.finish().await?;
    result
}

async fn exercise(fixture: &Fixture) -> TestResult {
    let success = invoke(
        fixture.url(),
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"inventory_search","arguments":{"account":"111111111111","region":"global","kind":"AWS::Example::Kind0","limit":2}}}"#,
        ],
    )?;
    if !success.status.success() {
        return Err(format!(
            "MCP search failed: {}",
            String::from_utf8_lossy(&success.stderr)
        )
        .into());
    }
    let initial_responses = response_lines(&success)?;
    let payload = tool_payload(initial_responses.first().ok_or("missing search response")?)?;
    if payload.get("status").and_then(Value::as_str) != Some("complete")
        || payload.get("evidence_ids") != Some(&serde_json::json!(["shared"]))
        || payload
            .get("query_digest")
            .and_then(Value::as_str)
            .is_none_or(|digest| digest.len() != 64)
        || payload
            .get("contract")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || payload
            .get("as_of")
            .and_then(|value| value.get("kind"))
            .and_then(Value::as_str)
            != Some("current_read_snapshot")
    {
        return Err(format!("unexpected local search evidence: {payload}").into());
    }

    let sequence = invoke(
        fixture.url(),
        &[
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inventory_search","arguments":{"account":"111111111111","region":"global","kind":"AWS::Example::Kind0","limit":2}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"delete_resource","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"inventory_search","arguments":{"account":"222222222222","region":"eu-west-1","kind":"AWS::Example::Kind0","limit":2}}}"#,
        ],
    )?;
    if !sequence.status.success() {
        return Err(format!(
            "MCP request sequence failed: {}",
            String::from_utf8_lossy(&sequence.stderr)
        )
        .into());
    }
    let responses = response_lines(&sequence)?;
    if responses.len() != 3 {
        return Err(format!("expected three MCP responses, got {}", responses.len()).into());
    }
    if responses
        .iter()
        .map(|response| response.get("id").and_then(Value::as_u64))
        .collect::<Vec<_>>()
        != [Some(2), Some(3), Some(4)]
    {
        return Err(
            format!("MCP responses did not preserve request identities: {responses:?}").into(),
        );
    }
    let prior = tool_payload(responses.first().ok_or("missing prior response")?)?;
    let denied = responses.get(1).ok_or("missing hostile response")?;
    if denied.pointer("/error/message").and_then(Value::as_str) != Some("Method not allowed") {
        return Err(format!("hostile method was not rejected: {denied}").into());
    }
    let recovered = tool_payload(responses.get(2).ok_or("missing recovery response")?)?;
    let prior_row = prior.pointer("/rows/0/region").and_then(Value::as_str);
    let recovered_row = recovered.pointer("/rows/0/region").and_then(Value::as_str);
    if prior.get("status").and_then(Value::as_str) != Some("complete")
        || recovered.get("status").and_then(Value::as_str) != Some("complete")
        || prior_row == recovered_row
        || recovered_row != Some("eu-west-1")
        || recovered.get("evidence_ids") != Some(&serde_json::json!(["shared"]))
    {
        return Err(format!("unexpected post-rejection result: {recovered}").into());
    }
    exercise_remaining_tools(fixture).await
}

async fn exercise_remaining_tools(fixture: &Fixture) -> TestResult {
    let responses = invoke(
        fixture.url(),
        &[
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"inventory_path","arguments":{"from":{"account":"111111111111","region":"global","kind":"AWS::Example::Kind0","id":"shared"},"to":{"account":"111111111111","region":"us-east-1","kind":"AWS::Example::Kind0","id":"shared"},"limit":2}}}"#,
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"inventory_history","arguments":{"limit":2}}}"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"named_query","arguments":{"query_id":"Q1","limit":2}}}"#,
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"inventory_history","arguments":{"search":"ListThings1","limit":2}}}"#,
        ],
    )?;
    if !responses.status.success() {
        return Err(format!(
            "MCP local tools failed: {}",
            String::from_utf8_lossy(&responses.stderr)
        )
        .into());
    }
    let output = response_lines(&responses)?;
    if output.len() != 4 {
        return Err(format!("expected four MCP responses, got {}", output.len()).into());
    }
    assert_path_result(tool_payload(
        output.first().ok_or("missing path response")?,
    )?)?;
    assert_history_page(tool_payload(
        output.get(1).ok_or("missing history response")?,
    )?)?;
    assert_named_query(tool_payload(
        output.get(2).ok_or("missing named query response")?,
    )?)?;
    assert_history_search(output.get(3).ok_or("missing filtered history response")?)?;
    assert_unavailable_historical_path(fixture).await?;
    assert_unavailable_historical_search(fixture).await?;
    assert_unavailable_historical_history(fixture).await
}

fn assert_path_result(path: Value) -> TestResult {
    let path_edge = path.pointer("/path/0");
    if path.get("status").and_then(Value::as_str) != Some("complete")
        || path
            .get("evidence_ids")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
        || path_edge
            .and_then(|edge| edge.pointer("/from/region"))
            .and_then(Value::as_str)
            != Some("global")
        || path_edge
            .and_then(|edge| edge.pointer("/to/region"))
            .and_then(Value::as_str)
            != Some("us-east-1")
        || path_edge
            .and_then(|edge| edge.get("source"))
            .and_then(Value::as_str)
            != Some("catalog")
        || path_edge
            .and_then(|edge| edge.get("evidence_id"))
            .and_then(Value::as_str)
            .is_none_or(|id| !id.starts_with("local-edge:") || id.len() != 75)
        || path_edge
            .and_then(|edge| edge.get("evidence_time"))
            .and_then(Value::as_str)
            != Some("not_observed")
    {
        return Err(format!("unexpected path result: {path}").into());
    }
    Ok(())
}

/// Sweep `two` began after `one` and did not observe the scope `one` had
/// completed, so both scopes on this page name `two`.
fn assert_history_page(history: Value) -> TestResult {
    let history_ids = history
        .get("evidence_ids")
        .and_then(Value::as_array)
        .ok_or("missing history evidence IDs")?;
    if history.get("status").and_then(Value::as_str) != Some("truncated")
        || history_ids != &vec![serde_json::json!("two"), serde_json::json!("two")]
    {
        return Err(format!("unexpected history result: {history}").into());
    }
    Ok(())
}

fn assert_named_query(named: Value) -> TestResult {
    if named.get("status").and_then(Value::as_str) != Some("complete")
        || named.get("evidence_ids") != Some(&serde_json::json!(["i-1", "i-2"]))
        || named
            .pointer("/query/plan_hash")
            .and_then(Value::as_str)
            .is_none_or(|digest| digest.len() != 64)
        || named
            .pointer("/provenance/revision_id")
            .and_then(Value::as_str)
            != Some("sample-revision-1")
        || named.pointer("/provenance/revision_time_ms") != Some(&serde_json::json!(1))
        || named
            .pointer("/provenance/catalog_digest")
            .and_then(Value::as_str)
            .is_none_or(|digest| digest.len() != 64)
    {
        return Err(format!("unexpected named query result: {named}").into());
    }
    Ok(())
}

fn assert_history_search(response: &Value) -> TestResult {
    let history = tool_payload(response)?;
    let scopes = history
        .pointer("/history/scopes")
        .and_then(Value::as_array)
        .ok_or("missing observed history scopes")?;
    if history.get("status").and_then(Value::as_str) != Some("complete")
        || scopes
            .iter()
            .filter_map(|scope| scope.get("sweep_id").and_then(Value::as_str))
            .collect::<Vec<_>>()
            != ["four"]
        || scopes.len() != 1
        || scopes
            .iter()
            .any(|scope| scope.get("operation").and_then(Value::as_str) != Some("ListThings1"))
    {
        return Err(format!("unexpected filtered history snapshot: {history}").into());
    }
    Ok(())
}

async fn assert_unavailable_historical_search(fixture: &Fixture) -> TestResult {
    let request = r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"inventory_search","arguments":{"region":"global","as_of_ms":1,"limit":2}}}"#;
    let output = invoke(fixture.url(), &[request])?;
    if !output.status.success() {
        return Err(format!(
            "MCP unavailable historical search failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let unavailable = tool_payload(
        response_lines(&output)?
            .first()
            .ok_or("missing historical search response")?,
    )?;
    if unavailable.get("status").and_then(Value::as_str) != Some("unavailable")
        || unavailable.get("evidence_ids") != Some(&serde_json::json!([]))
        || unavailable.pointer("/as_of/kind").and_then(Value::as_str) != Some("unavailable")
    {
        return Err(format!("historical search fabricated a snapshot: {unavailable}").into());
    }
    Ok(())
}

async fn assert_unavailable_historical_history(fixture: &Fixture) -> TestResult {
    let request = r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"inventory_history","arguments":{"as_of_ms":1,"limit":2}}}"#;
    let output = invoke(fixture.url(), &[request])?;
    if !output.status.success() {
        return Err(format!(
            "MCP unavailable historical history failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let unavailable = tool_payload(
        response_lines(&output)?
            .first()
            .ok_or("missing historical history response")?,
    )?;
    if unavailable.get("status").and_then(Value::as_str) != Some("unavailable")
        || unavailable.get("evidence_ids") != Some(&serde_json::json!([]))
        || unavailable.pointer("/as_of/kind").and_then(Value::as_str) != Some("unavailable")
    {
        return Err(format!("historical history fabricated a snapshot: {unavailable}").into());
    }
    Ok(())
}

async fn assert_unavailable_historical_path(fixture: &Fixture) -> TestResult {
    let request = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"inventory_path","arguments":{"from":{"account":"111111111111","region":"global","kind":"AWS::Example::Kind0","id":"shared"},"to":{"account":"111111111111","region":"us-east-1","kind":"AWS::Example::Kind0","id":"shared"},"as_of_ms":1,"limit":2}}}"#;
    let output = invoke(fixture.url(), &[request])?;
    if !output.status.success() {
        return Err(format!(
            "MCP unavailable historical path failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let unavailable = tool_payload(
        response_lines(&output)?
            .first()
            .ok_or("missing historical path response")?,
    )?;
    if unavailable.get("status").and_then(Value::as_str) != Some("unavailable")
        || unavailable.get("evidence_ids") != Some(&serde_json::json!([]))
        || unavailable.pointer("/as_of/kind").and_then(Value::as_str) != Some("unavailable")
    {
        return Err(format!("historical path fabricated a snapshot: {unavailable}").into());
    }
    Ok(())
}
