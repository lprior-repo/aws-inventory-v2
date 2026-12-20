use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{self, Write};

use super::finance::{FinanceAttributionKey, FinanceAttributionReport, FinanceAttributionSource};
use super::json::JsonError;
use crate::finance::attribution_coverage::AttributionCoverageState;
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification};
use crate::maps::graph::SnapshotCoverage;

pub(super) fn encode(report: &FinanceAttributionReport<'_>) -> Value {
    json!({
        "state": coverage_state(report.state),
        "evidence": {
            "observed_lines": report.observed_lines(),
            "matched_lines": report.matched_lines(),
            "unresolved_lines": report.unresolved_lines(),
        },
        "graph_coverage": report.graph_coverage().map(graph_coverage),
        "complete_attribution": report.complete_attribution(),
        "keys": report.keys().iter().map(key_json).collect::<Vec<_>>(),
        "totals": report.totals().iter().map(total_json).collect::<Vec<_>>(),
        "source": source_json(report.source()),
    })
}

pub(super) fn encoded_size(
    report: &FinanceAttributionReport<'_>,
    limit: usize,
) -> Result<usize, JsonError> {
    let mut writer = SizeWriter { bytes: 0, limit };
    write_bytes(&mut writer, b",\"finance_attribution\":")?;
    write_report(&mut writer, report)?;
    Ok(writer.bytes)
}

pub(super) fn validate(value: &Value) -> Result<(), JsonError> {
    let object = value
        .as_object()
        .ok_or(JsonError::InvalidField("finance_attribution"))?;
    let state = required_string(object, "state")?;
    let evidence = required_object(object, "evidence")?;
    let observed = bounded_count(evidence, "observed_lines")?;
    let matched = bounded_count(evidence, "matched_lines")?;
    let unresolved = bounded_count(evidence, "unresolved_lines")?;
    if matched.checked_add(unresolved) != Some(observed)
        || !state_matches_counts(state, observed, unresolved)
    {
        return Err(JsonError::InvalidField("finance_attribution.evidence"));
    }
    let graph_coverage = validate_graph_coverage(object.get("graph_coverage"))?;
    validate_complete_attribution(object.get("complete_attribution"), observed, unresolved)?;
    let keys = object
        .get("keys")
        .and_then(Value::as_array)
        .filter(|keys| keys.len() <= crate::finance::bill::MAX_BILL_LINES)
        .ok_or(JsonError::InvalidField("finance_attribution.keys"))?;
    let (key_observed, key_matched, key_unresolved) = validate_keys(keys)?;
    if (key_observed, key_matched, key_unresolved) != (observed, matched, unresolved) {
        return Err(JsonError::InvalidField("finance_attribution.keys"));
    }
    let totals = object
        .get("totals")
        .and_then(Value::as_array)
        .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
    validate_totals(totals, keys, (observed, matched, unresolved))?;
    validate_source(object.get("source"), observed, state, graph_coverage)
}

fn validate_keys(keys: &[Value]) -> Result<(usize, usize, usize), JsonError> {
    let mut counts = (0usize, 0usize, 0usize);
    for value in keys {
        let key = value
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.keys[]"))?;
        let observed = bounded_count(key, "observed_lines")?;
        let matched = bounded_count(key, "matched_lines")?;
        let unresolved = bounded_count(key, "unresolved_lines")?;
        if observed == 0 || matched.checked_add(unresolved) != Some(observed) {
            return Err(JsonError::InvalidField("finance_attribution.keys[]"));
        }
        validate_key_fields(key)?;
        validate_key_amounts(key)?;
        counts.0 = checked_count_sum(counts.0, observed)?;
        counts.1 = checked_count_sum(counts.1, matched)?;
        counts.2 = checked_count_sum(counts.2, unresolved)?;
    }
    Ok(counts)
}

fn validate_key_fields(key: &Map<String, Value>) -> Result<(), JsonError> {
    for field in [
        "payer_account",
        "usage_account",
        "region",
        "service",
        "usage",
    ] {
        required_string(key, field)?;
    }
    let year = key
        .get("period_year")
        .and_then(Value::as_u64)
        .and_then(|year| u16::try_from(year).ok());
    let month = key
        .get("period_month")
        .and_then(Value::as_u64)
        .and_then(|month| u8::try_from(month).ok())
        .filter(|month| (1..=12).contains(month));
    let currency = required_string(key, "currency")?;
    let resource = key
        .get("resource_id")
        .ok_or(JsonError::InvalidField("finance_attribution.resource_id"))?;
    let state = required_string(key, "state")?;
    if year.is_none_or(|year| year == 0)
        || month.is_none()
        || currency.len() != 3
        || !currency.bytes().all(|byte| byte.is_ascii_uppercase())
        || !(resource.is_null() || resource.is_string())
        || !matches!(state, "unknown" | "partial" | "complete")
    {
        return Err(JsonError::InvalidField("finance_attribution.key"));
    }
    let observed = bounded_count(key, "observed_lines")?;
    let unresolved = bounded_count(key, "unresolved_lines")?;
    if !state_matches_counts(state, observed, unresolved) {
        return Err(JsonError::InvalidField("finance_attribution.key.state"));
    }
    Ok(())
}

fn validate_key_amounts(key: &Map<String, Value>) -> Result<(), JsonError> {
    let observed = signed_amount(key, "observed_scaled_units")?;
    let matched = signed_amount(key, "matched_scaled_units")?;
    let unresolved = signed_amount(key, "unresolved_scaled_units")?;
    if matched.checked_add(unresolved) != Some(observed) {
        return Err(JsonError::InvalidField("finance_attribution.key.amounts"));
    }
    Ok(())
}

fn validate_source(
    value: Option<&Value>,
    observed: usize,
    state: &str,
    graph_coverage: Option<&str>,
) -> Result<(), JsonError> {
    let source = value
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField("finance_attribution.source"))?;
    match required_string(source, "kind")? {
        "reconciled" => validate_reconciled_source(source, observed, graph_coverage),
        "observed_empty" if graph_coverage.is_none() => {
            validate_empty_source(source, observed, state)
        }
        _ => Err(JsonError::InvalidField("finance_attribution.source")),
    }
}

fn validate_reconciled_source(
    source: &Map<String, Value>,
    observed: usize,
    graph_coverage: Option<&str>,
) -> Result<(), JsonError> {
    let source_graph_coverage = required_string(source, "graph_coverage")?;
    if required_string(source, "status")? != "provisional_unverified"
        || required_string(source, "qualification")?
            != "validated_cur_rows_without_authenticated_source"
        || source.get("provisional").and_then(Value::as_bool) != Some(true)
        || !known_graph_status(source_graph_coverage)
        || graph_coverage != Some(source_graph_coverage)
    {
        return Err(JsonError::InvalidField("finance_attribution.source"));
    }
    let files = source
        .get("files")
        .and_then(Value::as_array)
        .filter(|files| !files.is_empty() && files.len() <= crate::finance::bill::MAX_BILL_FILES)
        .ok_or(JsonError::InvalidField("finance_attribution.source.files"))?;
    let mut row_count = 0usize;
    for file in files {
        let file = file.as_object().ok_or(JsonError::InvalidField(
            "finance_attribution.source.files[]",
        ))?;
        validate_checksum(file.get("checksum"))?;
        let rows = file
            .get("source_rows")
            .and_then(Value::as_array)
            .filter(|rows| rows.len() <= crate::finance::bill::MAX_BILL_LINES)
            .ok_or(JsonError::InvalidField(
                "finance_attribution.source.source_rows",
            ))?;
        validate_source_rows(rows)?;
        row_count = checked_count_sum(row_count, rows.len())?;
    }
    if row_count != observed {
        return Err(JsonError::InvalidField(
            "finance_attribution.source.source_rows",
        ));
    }
    Ok(())
}

fn validate_empty_source(
    source: &Map<String, Value>,
    observed: usize,
    state: &str,
) -> Result<(), JsonError> {
    if observed != 0
        || state != "unknown"
        || source
            .get("file_id")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
    {
        return Err(JsonError::InvalidField(
            "finance_attribution.source.file_id",
        ));
    }
    validate_checksum(source.get("checksum"))
}

fn validate_source_rows(rows: &[Value]) -> Result<(), JsonError> {
    let mut previous = None;
    for row in rows {
        let number = row
            .as_u64()
            .and_then(|number| usize::try_from(number).ok())
            .ok_or(JsonError::InvalidField(
                "finance_attribution.source.source_rows",
            ))?;
        if previous.is_some_and(|previous| number <= previous) {
            return Err(JsonError::InvalidField(
                "finance_attribution.source.source_rows",
            ));
        }
        previous = Some(number);
    }
    Ok(())
}

fn validate_checksum(value: Option<&Value>) -> Result<(), JsonError> {
    if value.and_then(Value::as_array).is_some_and(|bytes| {
        bytes.len() == 32
            && bytes
                .iter()
                .all(|byte| byte.as_u64().is_some_and(|value| value <= 255))
    }) {
        Ok(())
    } else {
        Err(JsonError::InvalidField(
            "finance_attribution.source.checksum",
        ))
    }
}

fn validate_graph_coverage(value: Option<&Value>) -> Result<Option<&str>, JsonError> {
    match value {
        Some(Value::Null) => Ok(None),
        Some(Value::String(status)) if known_graph_status(status) => Ok(Some(status)),
        _ => Err(JsonError::InvalidField(
            "finance_attribution.graph_coverage",
        )),
    }
}

fn validate_complete_attribution(
    value: Option<&Value>,
    observed: usize,
    unresolved: usize,
) -> Result<(), JsonError> {
    match (observed, value) {
        (0, Some(Value::Null)) => Ok(()),
        (0, _) => Err(JsonError::InvalidField(
            "finance_attribution.complete_attribution",
        )),
        (_, Some(Value::Bool(complete))) if *complete == (unresolved == 0) => Ok(()),
        _ => Err(JsonError::InvalidField(
            "finance_attribution.complete_attribution",
        )),
    }
}

fn state_matches_counts(state: &str, observed: usize, unresolved: usize) -> bool {
    match state {
        "unknown" => observed == 0,
        "partial" => observed > 0 && unresolved > 0,
        "complete" => observed > 0 && unresolved == 0,
        _ => false,
    }
}

fn known_graph_status(value: &str) -> bool {
    matches!(value, "complete" | "partial" | "failed" | "unobserved")
}

fn checked_count_sum(left: usize, right: usize) -> Result<usize, JsonError> {
    left.checked_add(right)
        .filter(|sum| *sum <= crate::finance::bill::MAX_BILL_LINES)
        .ok_or(JsonError::InvalidField("finance_attribution.line_count"))
}

fn bounded_count(object: &Map<String, Value>, field: &'static str) -> Result<usize, JsonError> {
    object
        .get(field)
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count <= crate::finance::bill::MAX_BILL_LINES)
        .ok_or(JsonError::InvalidField("finance_attribution.line_count"))
}

fn signed_amount(object: &Map<String, Value>, field: &'static str) -> Result<i128, JsonError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .and_then(|amount| amount.parse::<i128>().ok())
        .ok_or(JsonError::InvalidField("finance_attribution.amount"))
}

fn required_object<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a Map<String, Value>, JsonError> {
    object
        .get(field)
        .and_then(Value::as_object)
        .ok_or(JsonError::InvalidField("finance_attribution.evidence"))
}

fn required_string<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a str, JsonError> {
    object
        .get(field)
        .and_then(Value::as_str)
        .ok_or(JsonError::InvalidField("finance_attribution.string"))
}

#[derive(Default)]
struct ExpectedTotal {
    observed_lines: usize,
    matched_lines: usize,
    unresolved_lines: usize,
    observed: i128,
    matched: i128,
    unresolved: i128,
}

fn validate_totals(
    totals: &[Value],
    keys: &[Value],
    counts: (usize, usize, usize),
) -> Result<(), JsonError> {
    let mut expected = BTreeMap::new();
    for key in keys {
        let key = key
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.keys[]"))?;
        let currency = required_string(key, "currency")?;
        let total = expected.entry(currency).or_insert_with(ExpectedTotal::default);
        total.observed_lines = checked_count_sum(
            total.observed_lines,
            bounded_count(key, "observed_lines")?,
        )?;
        total.matched_lines = checked_count_sum(
            total.matched_lines,
            bounded_count(key, "matched_lines")?,
        )?;
        total.unresolved_lines = checked_count_sum(
            total.unresolved_lines,
            bounded_count(key, "unresolved_lines")?,
        )?;
        total.observed = total
            .observed
            .checked_add(signed_amount(key, "observed_scaled_units")?)
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
        total.matched = total
            .matched
            .checked_add(signed_amount(key, "matched_scaled_units")?)
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
        total.unresolved = total
            .unresolved
            .checked_add(signed_amount(key, "unresolved_scaled_units")?)
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
    }
    if totals.len() != expected.len() {
        return Err(JsonError::InvalidField("finance_attribution.totals"));
    }
    let mut published_counts = (0usize, 0usize, 0usize);
    for value in totals {
        let total = value
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.totals[]"))?;
        let currency = required_string(total, "currency")?;
        let expected = expected
            .remove(currency)
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
        let observed = bounded_count(total, "observed_lines")?;
        let matched = bounded_count(total, "matched_lines")?;
        let unresolved = bounded_count(total, "unresolved_lines")?;
        let observed_amount = signed_amount(total, "observed_scaled_units")?;
        let matched_amount = signed_amount(total, "matched_scaled_units")?;
        let unresolved_amount = signed_amount(total, "unresolved_scaled_units")?;
        let state = required_string(total, "state")?;
        if (observed, matched, unresolved)
            != (
                expected.observed_lines,
                expected.matched_lines,
                expected.unresolved_lines,
            )
            || (observed_amount, matched_amount, unresolved_amount)
                != (expected.observed, expected.matched, expected.unresolved)
            || matched_amount.checked_add(unresolved_amount) != Some(observed_amount)
            || matched.checked_add(unresolved) != Some(observed)
            || !state_matches_counts(state, observed, unresolved)
        {
            return Err(JsonError::InvalidField("finance_attribution.totals[]"));
        }
        published_counts.0 = checked_count_sum(published_counts.0, observed)?;
        published_counts.1 = checked_count_sum(published_counts.1, matched)?;
        published_counts.2 = checked_count_sum(published_counts.2, unresolved)?;
    }
    if !expected.is_empty() || published_counts != counts {
        return Err(JsonError::InvalidField("finance_attribution.totals"));
    }
    Ok(())
}

fn total_json(total: &crate::finance::attribution_coverage::AttributionCoverageTotals) -> Value {
    let evidence = total.evidence();
    json!({
        "currency": String::from_utf8_lossy(&total.currency().code()).into_owned(),
        "state": coverage_state(total.state()),
        "observed_lines": evidence.observed_lines(),
        "matched_lines": evidence.matched_lines(),
        "unresolved_lines": evidence.unresolved_lines(),
        "observed_scaled_units": total.observed().scaled_units().to_string(),
        "matched_scaled_units": total.matched().scaled_units().to_string(),
        "unresolved_scaled_units": total.unresolved().scaled_units().to_string(),
    })
}

fn key_json(key: &FinanceAttributionKey<'_>) -> Value {
    json!({
        "payer_account": key.payer_account,
        "usage_account": key.usage_account,
        "region": key.region,
        "service": key.service,
        "usage": key.usage,
        "period_year": key.period_year,
        "period_month": key.period_month,
        "currency": String::from_utf8_lossy(&key.currency),
        "resource_id": key.resource_id,
        "state": coverage_state(key.state),
        "observed_lines": key.observed_lines,
        "matched_lines": key.matched_lines,
        "unresolved_lines": key.unresolved_lines,
        "observed_scaled_units": key.observed.to_string(),
        "matched_scaled_units": key.matched.to_string(),
        "unresolved_scaled_units": key.unresolved.to_string(),
    })
}

fn source_json(source: &FinanceAttributionSource) -> Value {
    match source {
        FinanceAttributionSource::Reconciled {
            status,
            qualification,
            graph_coverage: graph,
            provisional,
            files,
        } => json!({
            "kind": "reconciled",
            "status": calculation_status(*status),
            "qualification": qualification_status(*qualification),
            "graph_coverage": graph_coverage(*graph),
            "provisional": provisional,
            "files": files.iter().map(source_file_json).collect::<Vec<_>>(),
        }),
        FinanceAttributionSource::ObservedEmpty { file_id, checksum } => json!({
            "kind": "observed_empty",
            "file_id": file_id,
            "checksum": checksum,
        }),
    }
}

fn source_file_json(file: &super::finance::FinanceSourceFile) -> Value {
    json!({
        "checksum": file.checksum,
        "source_rows": file.source_rows,
    })
}

fn coverage_state(value: AttributionCoverageState) -> &'static str {
    match value {
        AttributionCoverageState::Unknown => "unknown",
        AttributionCoverageState::Partial => "partial",
        AttributionCoverageState::Complete => "complete",
    }
}

fn graph_coverage(value: SnapshotCoverage) -> &'static str {
    match value {
        SnapshotCoverage::Complete => "complete",
        SnapshotCoverage::Partial => "partial",
        SnapshotCoverage::Failed => "failed",
        SnapshotCoverage::Unobserved => "unobserved",
    }
}

fn calculation_status(value: BillCalculationStatus) -> &'static str {
    match value {
        BillCalculationStatus::ProvisionalUnverified => "provisional_unverified",
    }
}

fn qualification_status(value: BillEvidenceQualification) -> &'static str {
    match value {
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource => {
            "validated_cur_rows_without_authenticated_source"
        }
    }
}

fn write_report(
    writer: &mut SizeWriter,
    report: &FinanceAttributionReport<'_>,
) -> Result<(), JsonError> {
    write_bytes(writer, b"{")?;
    write_field(
        writer,
        "complete_attribution",
        &json!(report.complete_attribution()),
        false,
    )?;
    write_field(
        writer,
        "evidence",
        &json!({
            "observed_lines": report.observed_lines(),
            "matched_lines": report.matched_lines(),
            "unresolved_lines": report.unresolved_lines(),
        }),
        true,
    )?;
    write_field(
        writer,
        "graph_coverage",
        &json!(report.graph_coverage().map(graph_coverage)),
        true,
    )?;
    write_keys(writer, report.keys())?;
    write_totals(writer, report.totals())?;
    write_field(writer, "source", &source_json(report.source()), true)?;
    write_field(writer, "state", &json!(coverage_state(report.state)), true)?;
    write_bytes(writer, b"}")
}

fn write_keys(
    writer: &mut SizeWriter,
    keys: &[FinanceAttributionKey<'_>],
) -> Result<(), JsonError> {
    write_bytes(writer, b",\"keys\":[")?;
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            write_bytes(writer, b",")?;
        }
        write_value(writer, &key_json(key))?;
    }
    write_bytes(writer, b"]")
}

fn write_totals(
    writer: &mut SizeWriter,
    totals: &[crate::finance::attribution_coverage::AttributionCoverageTotals],
) -> Result<(), JsonError> {
    write_bytes(writer, b",\"totals\":[")?;
    for (index, total) in totals.iter().enumerate() {
        if index > 0 {
            write_bytes(writer, b",")?;
        }
        write_value(writer, &total_json(total))?;
    }
    write_bytes(writer, b"]")
}

fn write_field(
    writer: &mut SizeWriter,
    key: &str,
    value: &Value,
    comma: bool,
) -> Result<(), JsonError> {
    if comma {
        write_bytes(writer, b",")?;
    }
    write_value(writer, key)?;
    write_bytes(writer, b":")?;
    write_value(writer, value)
}

fn write_value<T: serde::Serialize + ?Sized>(
    writer: &mut SizeWriter,
    value: &T,
) -> Result<(), JsonError> {
    serde_json::to_writer(writer, value).map_err(|_| JsonError::InvalidField("json_bytes"))
}

fn write_bytes(writer: &mut SizeWriter, bytes: &[u8]) -> Result<(), JsonError> {
    writer
        .write_all(bytes)
        .map_err(|_| JsonError::InvalidField("json_bytes"))
}

struct SizeWriter {
    bytes: usize,
    limit: usize,
}

impl Write for SizeWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let Some(next) = self.bytes.checked_add(buffer.len()) else {
            return Err(io::Error::other("JSON size overflow"));
        };
        if next > self.limit {
            return Err(io::Error::other("JSON size limit exceeded"));
        }
        self.bytes = next;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
