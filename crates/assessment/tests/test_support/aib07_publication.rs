#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate decode errors with `?`"
)]

use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::attribution_coverage::{
    AttributionCoverage, AttributionCoverageState,
};
use inventory_assessment::maps::graph::SnapshotCoverage;
use inventory_assessment::prices::p01::{Currency, Money};
use inventory_assessment::report::json::{
    JsonError, decode as decode_assessment_json, encode as encode_assessment_json,
};
use serde_json::Value;
use std::error::Error;

pub(super) fn assert_published_coverage(
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    assert_eq!(coverage.state(), expected.0);
    if coverage
        .key_totals()
        .iter()
        .any(|key| key.observed().currency() != Currency::USD)
    {
        return Err("single-currency publication assertion received non-USD keys".into());
    }
    let totals = (
        sum_coverage(coverage, Currency::USD, |key| key.matched())?.scaled_units(),
        sum_coverage(coverage, Currency::USD, |key| key.unresolved())?.scaled_units(),
        sum_coverage(coverage, Currency::USD, |key| key.observed())?.scaled_units(),
    );
    assert_eq!(totals, (expected.3, expected.4, expected.5));
    let mut builder = ViewBuilder::new();
    builder.publish_finance_attribution(coverage)?;
    let encoded = encode_assessment_json(&builder.finish())?;
    let decoded = decode_assessment_json(&encoded)?;
    let report = decoded
        .finance_attribution()
        .ok_or("published finance coverage missing")?;
    assert_published_report(report, coverage, expected)?;
    assert_extensions_round_trip(&decoded)?;
    Ok(())
}

pub(super) fn assert_published_report(
    report: &Value,
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    assert_summary(report, coverage, expected)?;
    assert_source(report, coverage, expected)?;
    assert_published_totals(report, coverage)?;
    let keys = report
        .get("keys")
        .and_then(Value::as_array)
        .ok_or("published key totals missing")?;
    assert_keys(report, keys, coverage, expected)
}

pub(super) fn assert_published_totals(
    report: &Value,
    coverage: &AttributionCoverage<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    let published = report
        .get("totals")
        .and_then(Value::as_array)
        .ok_or("published currency totals missing")?;
    let expected = coverage.totals()?;
    assert_eq!(published.len(), expected.len());
    for (current_published, current_expected) in published.iter().zip(&expected) {
        let evidence = current_expected.evidence();
        let currency = String::from_utf8_lossy(&current_expected.currency().code()).into_owned();
        assert_eq!(
            current_published.get("currency").and_then(Value::as_str),
            Some(currency.as_str())
        );
        let state = match current_expected.state() {
            AttributionCoverageState::Unknown => "unknown",
            AttributionCoverageState::Partial => "partial",
            AttributionCoverageState::Complete => "complete",
            _ => return Err("unknown currency total state".into()),
        };
        assert_eq!(
            current_published.get("state").and_then(Value::as_str),
            Some(state)
        );
        for (field, count) in [
            ("observed_lines", evidence.observed_lines()),
            ("matched_lines", evidence.matched_lines()),
            ("unresolved_lines", evidence.unresolved_lines()),
        ] {
            assert_eq!(
                current_published.get(field).and_then(Value::as_u64),
                Some(u64::try_from(count)?)
            );
        }
        for (field, amount) in [
            ("observed_scaled_units", current_expected.observed()),
            ("matched_scaled_units", current_expected.matched()),
            ("unresolved_scaled_units", current_expected.unresolved()),
        ] {
            let owned_amount = amount.scaled_units().to_string();
            assert_eq!(
                current_published.get(field).and_then(Value::as_str),
                Some(owned_amount.as_str())
            );
        }
    }
    Ok(())
}

fn sum_coverage(
    coverage: &AttributionCoverage<'_, '_, '_>,
    currency: Currency,
    select: impl Fn(&inventory_assessment::finance::attribution_coverage::BillKeyCoverage<'_>) -> Money,
) -> Result<Money, Box<dyn Error>> {
    coverage
        .key_totals()
        .iter()
        .filter(|key| key.observed().currency() == currency)
        .try_fold(Money::new(0, currency), |total, key| {
            Ok(total.checked_add(select(key))?)
        })
}

pub(super) fn assert_extensions_round_trip(
    decoded: &inventory_assessment::report::json::AssessmentJson,
) -> Result<(), Box<dyn Error>> {
    let mut document: Value = serde_json::from_str(&decoded.clone().into_json_string()?)?;
    let extension = serde_json::json!({"future_finance": {"coverage": "unverified"}});
    let finance = document
        .get_mut("finance_attribution")
        .and_then(Value::as_object_mut)
        .ok_or("published finance object missing")?;
    finance.insert("future_extension".to_owned(), extension.clone());
    let decoded_extension = decode_assessment_json(&document.to_string())?;
    let round_trip = decoded_extension.clone().into_json_string()?;
    let round_trip_value: Value = serde_json::from_str(&round_trip)?;
    let round_trip_extension = round_trip_value
        .get("finance_attribution")
        .and_then(|item_finance| item_finance.get("future_extension"))
        .ok_or("finance extension was not retained")?;
    assert_eq!(round_trip_extension, &extension);
    assert_invalid_finance_field(&document, "finance_attribution.evidence", |report| {
        if let Some(object) = report.as_object_mut() {
            object.insert("state".to_owned(), Value::String("nonsense".to_owned()));
        }
    })?;
    assert_invalid_finance_field(&document, "finance_attribution.graph_coverage", |report| {
        if let Some(object) = report.as_object_mut() {
            object.insert(
                "graph_coverage".to_owned(),
                Value::String("nonsense".to_owned()),
            );
        }
    })?;
    if document
        .get("finance_attribution")
        .and_then(|report| report.get("source"))
        .and_then(|source| source.get("kind"))
        .and_then(Value::as_str)
        == Some("reconciled")
    {
        assert_invalid_finance_field(&document, "finance_attribution.source", |report| {
            if let Some(source) = report.get_mut("source").and_then(Value::as_object_mut) {
                source.insert("status".to_owned(), Value::String("nonsense".to_owned()));
            }
        })?;
        assert_invalid_finance_field(&document, "finance_attribution.source", |report| {
            if let Some(source) = report.get_mut("source").and_then(Value::as_object_mut) {
                source.insert(
                    "graph_coverage".to_owned(),
                    Value::String("nonsense".to_owned()),
                );
            }
        })?;
    }
    assert_invalid_finance_field(&document, "finance_attribution.source", |report| {
        if let Some(source) = report.get_mut("source").and_then(Value::as_object_mut) {
            source.insert("kind".to_owned(), Value::String("future_source".to_owned()));
        }
    })?;
    if let Some(graph) = document
        .get("finance_attribution")
        .and_then(|report| report.get("graph_coverage"))
        .and_then(Value::as_str)
    {
        assert_invalid_finance_field(&document, "finance_attribution.source", |report| {
            let nested = match graph {
                "complete" => "partial",
                _ => "complete",
            };
            if let Some(source) = report.get_mut("source").and_then(Value::as_object_mut) {
                source.insert(
                    "graph_coverage".to_owned(),
                    Value::String(nested.to_owned()),
                );
            }
        })?;
    }

    assert_invalid_finance_field(&document, "finance_attribution.totals", |report| {
        if let Some(object) = report.as_object_mut() {
            object.remove("totals");
        }
    })?;
    if document
        .get("finance_attribution")
        .and_then(|report| report.get("totals"))
        .and_then(Value::as_array)
        .is_some_and(|totals| !totals.is_empty())
    {
        assert_invalid_finance_field(&document, "finance_attribution.totals[]", |report| {
            if let Some(total) = report
                .get_mut("totals")
                .and_then(Value::as_array_mut)
                .and_then(|totals| totals.first_mut())
                .and_then(Value::as_object_mut)
            {
                total.insert(
                    "matched_scaled_units".to_owned(),
                    Value::String("1".to_owned()),
                );
            }
        })?;
    }

    let mut inconsistent = document.clone();
    let evidence = inconsistent
        .get_mut("finance_attribution")
        .and_then(|item_finance| item_finance.get_mut("evidence"))
        .and_then(Value::as_object_mut)
        .ok_or("published evidence object missing")?;
    let matched = evidence
        .get("matched_lines")
        .and_then(Value::as_u64)
        .ok_or("published matched count is not an integer")?;
    evidence.insert(
        "matched_lines".to_owned(),
        matched
            .checked_add(1)
            .ok_or("published matched count overflowed")?
            .into(),
    );
    assert!(matches!(
        decode_assessment_json(&inconsistent.to_string()),
        Err(JsonError::InvalidField("finance_attribution.evidence")),
    ));
    Ok(())
}

fn assert_invalid_finance_field(
    document: &Value,
    expected_field: &'static str,
    mutate: impl FnOnce(&mut Value),
) -> Result<(), Box<dyn Error>> {
    let mut invalid = document.clone();
    let report = invalid
        .get_mut("finance_attribution")
        .ok_or("published finance object missing")?;
    mutate(report);
    assert!(matches!(
        decode_assessment_json(&invalid.to_string()),
        Err(JsonError::InvalidField(field)) if field == expected_field,
    ));
    Ok(())
}

fn assert_summary(
    report: &Value,
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    let state = match expected.0 {
        AttributionCoverageState::Unknown => "unknown",
        AttributionCoverageState::Partial => "partial",
        AttributionCoverageState::Complete => "complete",
        _ => return Err("unknown attribution coverage state".into()),
    };
    assert_eq!(report.get("state").and_then(Value::as_str), Some(state));
    let evidence = report
        .get("evidence")
        .and_then(Value::as_object)
        .ok_or("published evidence missing")?;
    let counts = coverage.evidence();
    let expected_lines = expected
        .1
        .checked_add(expected.2)
        .ok_or("expected line count overflowed")?;
    assert_eq!(counts.observed_lines(), expected_lines);
    for (field, count) in [
        ("observed_lines", counts.observed_lines()),
        ("matched_lines", expected.1),
        ("unresolved_lines", expected.2),
    ] {
        assert_eq!(
            evidence.get(field).and_then(Value::as_u64),
            Some(u64::try_from(count)?)
        );
    }
    let complete = (counts.observed_lines() > 0).then_some(
        expected.2 == 0 && coverage.graph_coverage() == Some(SnapshotCoverage::Complete),
    );
    assert_eq!(
        report.get("complete_attribution").and_then(Value::as_bool),
        complete
    );
    Ok(())
}

fn assert_source(
    report: &Value,
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    let graph_coverage = coverage.graph_coverage();
    let source = report
        .get("source")
        .and_then(Value::as_object)
        .ok_or("published source missing")?;
    if coverage.evidence().observed_lines() == 0 {
        return assert_empty_source(report, source, coverage);
    }
    assert_reconciled_source(report, source, coverage, graph_coverage, expected)
}

fn assert_empty_source(
    report: &Value,
    source: &serde_json::Map<String, Value>,
    coverage: &AttributionCoverage<'_, '_, '_>,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        source.get("kind").and_then(Value::as_str),
        Some("observed_empty")
    );
    assert_eq!(
        source.get("file_id").and_then(Value::as_str),
        coverage.observed_empty_file_id()
    );
    let checksum = coverage
        .observed_empty_checksum()
        .ok_or("observed-empty checksum missing")?;
    assert_eq!(source.get("checksum"), Some(&serde_json::json!(checksum)));
    assert_eq!(report.get("graph_coverage"), Some(&Value::Null));
    Ok(())
}

fn assert_reconciled_source(
    report: &Value,
    source: &serde_json::Map<String, Value>,
    coverage: &AttributionCoverage<'_, '_, '_>,
    graph_coverage: Option<SnapshotCoverage>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        source.get("kind").and_then(Value::as_str),
        Some("reconciled")
    );
    assert_eq!(
        source.get("status").and_then(Value::as_str),
        Some("provisional_unverified")
    );
    assert_eq!(
        source.get("qualification").and_then(Value::as_str),
        Some("validated_cur_rows_without_authenticated_source")
    );
    assert_eq!(
        source.get("provisional").and_then(Value::as_bool),
        Some(true)
    );
    let expected_graph = match graph_coverage {
        Some(SnapshotCoverage::Complete) => "complete",
        Some(SnapshotCoverage::Partial) => "partial",
        _ => return Err("reconciled coverage is missing a supported graph status".into()),
    };
    assert_eq!(
        report.get("graph_coverage").and_then(Value::as_str),
        Some(expected_graph)
    );
    let files = source
        .get("files")
        .and_then(Value::as_array)
        .ok_or("published source files missing")?;
    assert_eq!(files.len(), 1);
    let file = files.first().ok_or("published source file missing")?;
    assert_eq!(
        file.get("checksum").and_then(Value::as_array).map(Vec::len),
        Some(32)
    );
    assert_expected_source_rows(file, expected)?;
    let source_bill = coverage
        .source_bill()
        .ok_or("reconciled source bill missing")?;
    assert_source_files(files, source_bill)?;
    assert_inconsistent_evidence_rejected(report)
}

fn assert_expected_source_rows(
    file: &Value,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    let expected_rows = expected
        .1
        .checked_add(expected.2)
        .ok_or("expected row count overflowed")?;
    assert_source_rows(file, expected_rows)
}

fn assert_source_files(
    files: &[Value],
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(files.len(), bill.source_evidence().len());
    for (index, file) in files.iter().enumerate() {
        let (evidence, source_rows) = bill
            .source_rows(index)
            .ok_or("source file evidence missing")?;
        assert_eq!(
            file.get("checksum"),
            Some(&serde_json::json!(evidence.content_checksum()))
        );
        assert_eq!(
            file.get("source_rows"),
            Some(&serde_json::json!(source_rows))
        );
    }
    Ok(())
}

fn assert_inconsistent_evidence_rejected(report: &Value) -> Result<(), Box<dyn Error>> {
    let mut inconsistent = report.clone();
    let evidence = inconsistent
        .get_mut("evidence")
        .and_then(Value::as_object_mut)
        .ok_or("published evidence object missing")?;
    let matched = evidence
        .get("matched_lines")
        .and_then(Value::as_u64)
        .ok_or("published matched count is not an integer")?;
    evidence.insert(
        "matched_lines".to_owned(),
        matched
            .checked_add(1)
            .ok_or("published matched count overflowed")?
            .into(),
    );
    assert!(matches!(
        decode_assessment_json(&finance_test_document(inconsistent)?),
        Err(JsonError::InvalidField("finance_attribution.evidence")),
    ));
    Ok(())
}

fn finance_test_document(report: Value) -> Result<String, Box<dyn Error>> {
    let builder = ViewBuilder::new();
    let encoded = encode_assessment_json(&builder.finish())?;
    let mut document: Value = serde_json::from_str(&encoded)?;
    document
        .as_object_mut()
        .ok_or("assessment JSON root is not an object")?
        .insert("finance_attribution".to_owned(), report);
    Ok(document.to_string())
}

fn assert_source_rows(file: &Value, expected_count: usize) -> Result<(), Box<dyn Error>> {
    let rows = file
        .get("source_rows")
        .and_then(Value::as_array)
        .ok_or("published source rows missing")?;
    assert_eq!(rows.len(), expected_count);
    let mut previous = None;
    for row in rows {
        let number = row
            .as_u64()
            .ok_or("published source row is not an integer")?;
        assert!(previous.is_none_or(|prior| prior < number));
        previous = Some(number);
    }
    Ok(())
}

fn assert_keys(
    report: &Value,
    keys: &[Value],
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    assert_eq!(keys.len(), coverage.key_totals().len());
    for (published, expected_key) in keys.iter().zip(coverage.key_totals()) {
        assert_key(published, expected_key)?;
    }
    assert_key_amounts(keys, coverage, expected)?;
    if !keys.is_empty() {
        let mut inconsistent = report.clone();
        let first_key = inconsistent
            .get_mut("keys")
            .and_then(Value::as_array_mut)
            .and_then(|item_keys| item_keys.first_mut())
            .and_then(Value::as_object_mut)
            .ok_or("published first key missing")?;
        let observed = first_key
            .get("observed_scaled_units")
            .and_then(Value::as_str)
            .ok_or("published observed key total is missing")?
            .parse::<i128>()?;
        let changed = observed.checked_add(1).ok_or("key total overflowed")?;
        first_key.insert(
            "observed_scaled_units".to_owned(),
            Value::String(changed.to_string()),
        );
        assert!(matches!(
            decode_assessment_json(&finance_test_document(inconsistent)?),
            Err(JsonError::InvalidField("finance_attribution.key.amounts")),
        ));
    }
    Ok(())
}

fn assert_key_amounts(
    keys: &[Value],
    coverage: &AttributionCoverage<'_, '_, '_>,
    expected: (AttributionCoverageState, usize, usize, i128, i128, i128),
) -> Result<(), Box<dyn Error>> {
    for total in coverage.totals()? {
        let code = total.currency().code();
        let currency = std::str::from_utf8(&code)?;
        for (field, amount) in [
            ("matched_scaled_units", total.matched()),
            ("unresolved_scaled_units", total.unresolved()),
            ("observed_scaled_units", total.observed()),
        ] {
            assert_eq!(
                sum_published_amounts(keys, currency, field)?,
                amount.scaled_units()
            );
        }
    }
    let mut currencies = coverage
        .key_totals()
        .iter()
        .map(|key| key.observed().currency());
    if let Some(first) = currencies.next()
        && currencies.all(|currency| currency == first)
    {
        let code = first.code();
        let currency = std::str::from_utf8(&code)?;
        for (field, expected_total) in [
            ("matched_scaled_units", expected.3),
            ("unresolved_scaled_units", expected.4),
            ("observed_scaled_units", expected.5),
        ] {
            assert_eq!(
                sum_published_amounts(keys, currency, field)?,
                expected_total
            );
        }
    }
    Ok(())
}

fn sum_published_amounts(
    keys: &[Value],
    currency: &str,
    field: &'static str,
) -> Result<i128, Box<dyn Error>> {
    keys.iter()
        .filter(|key| key.get("currency").and_then(Value::as_str) == Some(currency))
        .try_fold(0_i128, |sum, key| {
            let amount = key
                .get(field)
                .and_then(Value::as_str)
                .ok_or("published amount missing")?
                .parse::<i128>()?;
            sum.checked_add(amount)
                .ok_or_else(|| "published total overflowed".into())
        })
}

fn assert_key(
    published: &Value,
    expected: &inventory_assessment::finance::attribution_coverage::BillKeyCoverage<'_>,
) -> Result<(), Box<dyn Error>> {
    let key = expected.key();
    let period = key.period();
    for (field, value) in [
        ("payer_account", key.payer_account()),
        ("region", key.region()),
        ("service", key.service()),
        ("usage", key.usage()),
    ] {
        assert_eq!(published.get(field).and_then(Value::as_str), Some(value));
    }
    assert_eq!(
        published.get("usage_account").and_then(Value::as_str),
        key.usage_account()
    );
    let currency = key.currency().code();
    assert_eq!(
        published.get("currency").and_then(Value::as_str),
        Some(std::str::from_utf8(&currency)?)
    );
    assert_eq!(
        published.get("period_year").and_then(Value::as_u64),
        Some(u64::from(period.year()))
    );
    assert_eq!(
        published.get("period_month").and_then(Value::as_u64),
        Some(u64::from(period.month()))
    );
    assert_eq!(
        published.get("resource_id").and_then(Value::as_str),
        key.resource_id()
    );
    let key_state = match expected.state() {
        AttributionCoverageState::Unknown => "unknown",
        AttributionCoverageState::Partial => "partial",
        AttributionCoverageState::Complete => "complete",
        _ => return Err("unknown attribution key coverage state".into()),
    };
    assert_eq!(
        published.get("state").and_then(Value::as_str),
        Some(key_state)
    );
    let evidence = expected.evidence();
    for (field, count) in [
        ("observed_lines", evidence.observed_lines()),
        ("matched_lines", evidence.matched_lines()),
        ("unresolved_lines", evidence.unresolved_lines()),
    ] {
        assert_eq!(
            published.get(field).and_then(Value::as_u64),
            Some(u64::try_from(count)?)
        );
    }
    for (field, amount) in [
        ("observed_scaled_units", expected.observed().scaled_units()),
        ("matched_scaled_units", expected.matched().scaled_units()),
        (
            "unresolved_scaled_units",
            expected.unresolved().scaled_units(),
        ),
    ] {
        let amount_text = amount.to_string();
        assert_eq!(
            published.get(field).and_then(Value::as_str),
            Some(amount_text.as_str())
        );
    }
    Ok(())
}
