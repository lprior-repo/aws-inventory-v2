use super::*;
use crate::query_command::dispatch::library_query;
use inventory_assessment::query::{
    library::{Subject, inventory_snapshot_schema},
    q03::{
        AsOfError, ColumnSchema, EvalRow, QueryOutcome, QueryProvenance, QueryReject, Scalar,
        ScalarType, TruncationReason,
    },
};
use inventory_core::inventory::{AccountId, Region};
use std::sync::Arc;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn check(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn check_eq<T: PartialEq + std::fmt::Debug>(actual: T, expected: T) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}").into())
    }
}

fn is_lower_hex_64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[test]
fn render_list_includes_bundled_and_all_library_queries() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let (output, code) = render_list(&local, &library, &schema)?;
    check_eq(code, ExitCode::SUCCESS)?;
    let parsed: Value = serde_json::from_str(&output)?;
    let entries = parsed
        .get("queries")
        .and_then(Value::as_array)
        .ok_or("missing queries array")?;
    check_eq(entries.len(), 102)?;
    let first = entries.first().ok_or("missing first entry")?;
    check_eq(first.get("id").and_then(Value::as_str), Some("Q1"))?;
    let mut has_q11 = false;
    let mut has_q205 = false;
    for entry in entries {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .ok_or("missing entry id")?;
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .ok_or("missing entry name")?;
        let plan_hash = entry
            .get("plan_hash")
            .and_then(Value::as_str)
            .ok_or("missing plan_hash")?;
        check(!name.is_empty(), "empty query name")?;
        check(entry.get("version").is_some(), "missing version")?;
        check(is_lower_hex_64(plan_hash), "plan_hash is not 64-char hex")?;
        if id == "Q11" {
            has_q11 = true;
        }
        if id == "Q205" {
            has_q205 = true;
        }
    }
    check(has_q11, "missing Q11 in query list")?;
    check(has_q205, "missing Q205 in query list")?;
    Ok(())
}

#[test]
fn render_query_formats_bundled_query_metadata_and_sql() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let query = local.resolve_selector("Q1")?;
    let (output, code) = render_query(&query)?;
    check_eq(code, ExitCode::SUCCESS)?;
    let parsed: Value = serde_json::from_str(&output)?;
    check_eq(parsed.get("id").and_then(Value::as_str), Some("Q1"))?;
    check_eq(
        parsed.get("name").and_then(Value::as_str),
        Some(query.name()),
    )?;
    check_eq(parsed.get("sql").and_then(Value::as_str), Some(query.sql()))?;
    let plan_hash = parsed
        .get("plan_hash")
        .and_then(Value::as_str)
        .ok_or("missing plan_hash")?;
    check(is_lower_hex_64(plan_hash), "plan_hash is not 64-char hex")?;
    let relations = parsed
        .get("required_relations")
        .and_then(Value::as_array)
        .ok_or("missing required_relations")?;
    check_eq(relations.len(), query.required_relations().len())?;
    check(parsed.get("library").is_none(), "unexpected library key")?;
    Ok(())
}

#[test]
fn render_library_query_adds_library_notes_for_every_question() -> TestResult {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    for question in Question::ALL {
        let query = library_query(&library, &schema, Subject::Instances, question)?;
        let (output, code) = render_library_query(&query, Subject::Instances, question)?;
        check_eq(code, ExitCode::SUCCESS)?;
        let parsed: Value = serde_json::from_str(&output)?;
        check_eq(
            parsed.get("id").and_then(Value::as_str),
            Some(query.id().to_string().as_str()),
        )?;
        let inputs = parsed
            .pointer("/library/inputs")
            .and_then(Value::as_array)
            .ok_or("missing library inputs")?;
        check_eq(inputs.len(), 3)?;
        let note = parsed.pointer("/library/note").and_then(Value::as_str);
        match question {
            Question::MissingDetails => {
                check(
                    note.is_some_and(|text| text.contains("not_captured")),
                    "missing not_captured note",
                )?;
            }
            Question::ByState => {
                check(
                    note.is_some_and(|text| text.contains("not observed")),
                    "missing not observed note",
                )?;
            }
            Question::Identifiers | Question::CountByAccount | Question::CountByRegion => {
                check(note.is_none(), "unexpected note for question")?;
            }
        }
    }
    Ok(())
}

#[test]
fn render_library_answer_formats_answer_json_with_filters_and_scopes() -> TestResult {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let query = library_query(&library, &schema, Subject::Instances, Question::Identifiers)?;
    let account = AccountId::parse("111111111111")?;
    let region = Region::parse("us-east-1")?;
    let request = LibraryRequest {
        subject: Subject::Instances,
        question: Question::Identifiers,
        account: Some(account.clone()),
        region: Some(region.clone()),
    };
    let answer = LibraryAnswer {
        columns: vec![
            ColumnSchema::new("account_id", ScalarType::Text, false),
            ColumnSchema::new("region", ScalarType::Text, false),
            ColumnSchema::new("resource_id", ScalarType::Text, false),
        ],
        rows: vec![EvalRow(vec![
            Scalar::Text(Arc::from("111111111111")),
            Scalar::Text(Arc::from("us-east-1")),
            Scalar::Text(Arc::from("i-123")),
        ])],
        provenance: QueryProvenance::new("rev-9", 42, [0xab; 32]),
        scopes: vec![(account, region)],
        truncated: false,
    };
    let (output, code) = render_library_answer(&query, &answer, &request)?;
    check_eq(code, ExitCode::SUCCESS)?;
    let parsed: Value = serde_json::from_str(&output)?;
    check_eq(parsed.pointer("/status"), Some(&json!("complete")))?;
    check_eq(parsed.pointer("/query/id"), Some(&json!("Q11")))?;
    check_eq(
        parsed.pointer("/filters"),
        Some(&json!({"account_id": "111111111111", "region": "us-east-1"})),
    )?;
    check_eq(parsed.pointer("/evidence_ids"), Some(&json!(["i-123"])))?;
    check_eq(
        parsed.pointer("/scopes"),
        Some(&json!([{"account_id": "111111111111", "region": "us-east-1"}])),
    )?;
    check_eq(
        parsed.pointer("/provenance/catalog_digest"),
        Some(&json!("ab".repeat(32))),
    )?;
    Ok(())
}

#[test]
fn render_outcome_complete_returns_success_and_rows_without_truncation() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let query = local.resolve_selector("Q1")?;
    let outcome = QueryOutcome::Complete {
        columns: vec![
            ColumnSchema::new("nullable", ScalarType::Text, true),
            ColumnSchema::new("flag", ScalarType::Boolean, false),
            ColumnSchema::new("count", ScalarType::Integer, false),
            ColumnSchema::new("label", ScalarType::Text, false),
            ColumnSchema::new("ts", ScalarType::TimestampMillis, false),
        ],
        rows: vec![EvalRow(vec![
            Scalar::Null,
            Scalar::Boolean(true),
            Scalar::Integer(7),
            Scalar::Text(Arc::from("ok")),
            Scalar::TimestampMillis(1_700_000_000_000),
        ])],
        provenance: QueryProvenance::new("rev-1", 100, [0x0f; 32]),
    };
    let (output, code) = render_outcome(&query, outcome)?;
    check_eq(code, ExitCode::SUCCESS)?;
    let parsed: Value = serde_json::from_str(&output)?;
    check_eq(parsed.pointer("/status"), Some(&json!("complete")))?;
    check_eq(parsed.pointer("/query/id"), Some(&json!("Q1")))?;
    check_eq(
        parsed.pointer("/columns"),
        Some(&json!(["nullable", "flag", "count", "label", "ts"])),
    )?;
    check_eq(
        parsed.pointer("/rows"),
        Some(&json!([[null, true, 7, "ok", 1_700_000_000_000_i64]])),
    )?;
    check_eq(
        parsed.pointer("/provenance/revision_id"),
        Some(&json!("rev-1")),
    )?;
    check_eq(
        parsed.pointer("/provenance/revision_time_ms"),
        Some(&json!(100)),
    )?;
    check_eq(
        parsed.pointer("/provenance/catalog_digest"),
        Some(&json!("0f".repeat(32))),
    )?;
    check(
        parsed.get("truncation_reason").is_none(),
        "complete outcome must not have truncation_reason",
    )?;
    Ok(())
}

#[test]
fn render_outcome_truncated_returns_exit_code_2_and_truncation_reason() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let query = local.resolve_selector("Q1")?;
    for (reason, label) in [
        (TruncationReason::RowLimit, "RowLimit"),
        (TruncationReason::ByteLimit, "ByteLimit"),
        (TruncationReason::CellLimit, "CellLimit"),
        (TruncationReason::WorkLimit, "WorkLimit"),
        (TruncationReason::ElapsedTime, "ElapsedTime"),
    ] {
        let outcome = QueryOutcome::Truncated {
            columns: vec![ColumnSchema::new("id", ScalarType::Integer, false)],
            rows: vec![EvalRow(vec![Scalar::Integer(1)])],
            reason,
            provenance: QueryProvenance::new("rev-2", 200, [0x01; 32]),
        };
        let (output, code) = render_outcome(&query, outcome)?;
        check_eq(code, ExitCode::from(2))?;
        let parsed: Value = serde_json::from_str(&output)?;
        check_eq(parsed.pointer("/status"), Some(&json!("truncated")))?;
        check_eq(
            parsed.pointer("/truncation_reason"),
            Some(&Value::String(label.to_owned())),
        )?;
        check_eq(parsed.pointer("/rows"), Some(&json!([[1]])))?;
    }
    Ok(())
}

#[test]
fn render_outcome_maps_cancelled_rejected_and_unavailable_to_errors() -> TestResult {
    let local = q08::LocalQueryCatalog::bundled()?;
    let query = local.resolve_selector("Q1")?;
    match render_outcome(&query, QueryOutcome::Cancelled) {
        Err(LocalQueryCliError::Cancelled) => {}
        other => return Err(format!("expected Cancelled error, got {other:?}").into()),
    }
    match render_outcome(&query, QueryOutcome::Rejected(QueryReject::SqlBytesLimit)) {
        Err(LocalQueryCliError::Rejected(QueryReject::SqlBytesLimit)) => {}
        other => return Err(format!("expected Rejected error, got {other:?}").into()),
    }
    match render_outcome(
        &query,
        QueryOutcome::Unavailable(AsOfError::NoRevisionAtOrBefore),
    ) {
        Err(LocalQueryCliError::Unavailable(AsOfError::NoRevisionAtOrBefore)) => {}
        other => return Err(format!("expected Unavailable error, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn scalar_json_converts_all_scalar_variants() {
    assert_eq!(scalar_json(&Scalar::Null), Value::Null);
    assert_eq!(scalar_json(&Scalar::Boolean(true)), json!(true));
    assert_eq!(scalar_json(&Scalar::Boolean(false)), json!(false));
    assert_eq!(scalar_json(&Scalar::Integer(-42)), json!(-42));
    assert_eq!(scalar_json(&Scalar::Integer(0)), json!(0));
    assert_eq!(
        scalar_json(&Scalar::Text(Arc::from("alpha"))),
        json!("alpha")
    );
    assert_eq!(
        scalar_json(&Scalar::TimestampMillis(1_700_000_000_000)),
        json!(1_700_000_000_000_i64)
    );
}

#[test]
fn hex_digest_formats_32_bytes_as_lowercase_hex() -> TestResult {
    check_eq(hex_digest([0x00; 32])?, "0".repeat(64))?;
    check_eq(hex_digest([0xff; 32])?, "f".repeat(64))?;
    let mixed = [
        0x00, 0x01, 0x09, 0x0a, 0x0f, 0x10, 0x2a, 0x3b, 0x4c, 0x5d, 0x6e, 0x7f, 0x80, 0x91, 0xa2,
        0xb3, 0xc4, 0xd5, 0xe6, 0xf7, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa,
        0xbb, 0xcc,
    ];
    check_eq(
        hex_digest(mixed)?,
        "0001090a0f102a3b4c5d6e7f8091a2b3c4d5e6f7112233445566778899aabbcc".to_owned(),
    )?;
    Ok(())
}

#[test]
fn refusal_message_and_exit_code_match_cli_contract() {
    assert_eq!(REFUSED, 3);
    assert_eq!(
        refusal_message(Reason::DatabaseRequired),
        "aws-inventory: query refused: database_required"
    );
    assert_eq!(
        refusal_message(Reason::NotSwept),
        "aws-inventory: query refused: not_swept"
    );
    assert_eq!(
        refusal_message(Reason::CatalogMismatch),
        "aws-inventory: query refused: catalog_mismatch"
    );
}
