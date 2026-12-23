use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{self, Write};

use super::finance::{FinanceAttributionKey, FinanceAttributionReport, FinanceAttributionSource};
use super::json::JsonError;
use crate::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FX_SCALE, ObservationWindow, SeriesAnnualization,
    SeriesUnavailable, recompute_annualized_units,
};
use crate::finance::attribution_coverage::AttributionCoverageState;
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification};
use crate::finance::cost_trend::TrendScope;
use crate::finance::gpu_sagemaker_spend::{
    ComputeProduct, classify_codes, compute_service_code, gpu_usage_product_code,
    known_compute_service_code,
};
use crate::maps::graph::SnapshotCoverage;

pub(super) fn encode(report: &FinanceAttributionReport<'_>) -> Value {
    let compute = is_compute_report(report);
    let mut encoded = json!({
        "state": coverage_state(report.state),
        "evidence": {
            "observed_lines": report.observed_lines(),
            "matched_lines": report.matched_lines(),
            "unresolved_lines": report.unresolved_lines(),
        },
        "graph_coverage": report.graph_coverage().map(graph_coverage),
        "complete_attribution": report.complete_attribution(),
        "keys": report.keys().iter().map(key_json).collect::<Vec<_>>(),
        "source": source_json(report.source()),
    });
    if !compute && let Some(object) = encoded.as_object_mut() {
        object.insert(
            "totals".to_owned(),
            Value::Array(report.totals().iter().map(total_json).collect()),
        );
    }
    if compute && let Some(object) = encoded.as_object_mut() {
        object.insert(
            "totals".to_owned(),
            Value::Array(
                report
                    .compute_totals
                    .iter()
                    .map(compute_total_json)
                    .collect(),
            ),
        );
    }
    if let Some(annualization) = report
        .annualization()
        .filter(|annualization| self_evidencing_annualization(annualization))
        && let Some(object) = encoded.as_object_mut()
    {
        object.insert(
            "annualization".to_owned(),
            annualization_json(annualization),
        );
    }
    encoded
}

pub(super) fn encoded_size(
    report: &FinanceAttributionReport<'_>,
    limit: usize,
) -> Result<usize, JsonError> {
    encoded_size_for_field(report, limit, "finance_attribution")
}

pub(super) fn encoded_compute_size(
    report: &FinanceAttributionReport<'_>,
    limit: usize,
) -> Result<usize, JsonError> {
    encoded_size_for_field(report, limit, "compute_finance_attribution")
}

fn encoded_size_for_field(
    report: &FinanceAttributionReport<'_>,
    limit: usize,
    field: &str,
) -> Result<usize, JsonError> {
    let mut writer = SizeWriter { bytes: 0, limit };
    write_bytes(&mut writer, b",\"")?;
    write_bytes(&mut writer, field.as_bytes())?;
    write_bytes(&mut writer, b"\":")?;
    write_report(&mut writer, report)?;
    Ok(writer.bytes)
}

pub(super) fn validate_compute(value: &Value) -> Result<(), JsonError> {
    validate(value).map_err(|error| match error {
        JsonError::InvalidField(field) if field.starts_with("finance_attribution") => {
            JsonError::InvalidField("compute_finance_attribution")
        }
        other => other,
    })?;
    if value
        .get("evidence")
        .and_then(|evidence| evidence.get("observed_lines"))
        .and_then(Value::as_u64)
        == Some(0)
    {
        return Err(JsonError::InvalidField(
            "compute_finance_attribution.evidence",
        ));
    }
    if value
        .get("source")
        .and_then(|source| source.get("kind"))
        .and_then(Value::as_str)
        != Some("reconciled")
    {
        return Err(JsonError::InvalidField(
            "compute_finance_attribution.source",
        ));
    }
    let keys_valid = value
        .get("keys")
        .and_then(Value::as_array)
        .is_some_and(|keys| keys.iter().all(valid_compute_key));
    if !keys_valid {
        return Err(JsonError::InvalidField("compute_finance_attribution.keys"));
    }
    Ok(())
}

fn is_compute_report(report: &FinanceAttributionReport<'_>) -> bool {
    !report.keys().is_empty() && report.keys().iter().all(|key| key.product.is_some())
}

fn valid_compute_key(key: &Value) -> bool {
    let (Some(service), Some(usage), Some(region), Some(product)) = (
        key.get("service").and_then(Value::as_str),
        key.get("usage").and_then(Value::as_str),
        key.get("region").and_then(Value::as_str),
        key.get("product").and_then(Value::as_str),
    ) else {
        return false;
    };
    let service_code = compute_service_code(service);
    if !known_compute_service_code(service_code) {
        return false;
    }
    let expected = classify_codes(
        service_code,
        gpu_usage_product_code(service_code, usage, region),
    );
    if product != expected.as_str()
        || !zero_count_has_zero_amount(key, "observed_lines", "observed_scaled_units")
        || !zero_count_has_zero_amount(key, "matched_lines", "matched_scaled_units")
        || !zero_count_has_zero_amount(key, "unresolved_lines", "unresolved_scaled_units")
    {
        return false;
    }
    expected != ComputeProduct::Unclassified
        || (key.get("matched_lines").and_then(Value::as_u64) == Some(0)
            && key
                .get("matched_scaled_units")
                .and_then(Value::as_str)
                .and_then(|amount| amount.parse::<i128>().ok())
                == Some(0))
}

fn zero_count_has_zero_amount(key: &Value, count_field: &str, amount_field: &str) -> bool {
    key.get(count_field).and_then(Value::as_u64) != Some(0)
        || key
            .get(amount_field)
            .and_then(Value::as_str)
            .and_then(|amount| amount.parse::<i128>().ok())
            == Some(0)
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
    let graph_coverage = validate_graph_coverage(object.get("graph_coverage"))?;
    if matched.checked_add(unresolved) != Some(observed)
        || !state_matches_counts(state, observed, unresolved, graph_coverage)
    {
        return Err(JsonError::InvalidField("finance_attribution.evidence"));
    }
    validate_complete_attribution(
        object.get("complete_attribution"),
        observed,
        unresolved,
        graph_coverage,
    )?;
    let keys = object
        .get("keys")
        .and_then(Value::as_array)
        .filter(|keys| keys.len() <= crate::finance::bill::MAX_BILL_LINES)
        .ok_or(JsonError::InvalidField("finance_attribution.keys"))?;
    let (key_observed, key_matched, key_unresolved) = validate_keys(keys, graph_coverage)?;
    if (key_observed, key_matched, key_unresolved) != (observed, matched, unresolved) {
        return Err(JsonError::InvalidField("finance_attribution.keys"));
    }
    let totals = object
        .get("totals")
        .and_then(Value::as_array)
        .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
    validate_totals(
        totals,
        keys,
        (observed, matched, unresolved),
        graph_coverage,
    )?;
    validate_annualization(object.get("annualization"), keys)?;
    validate_source(object.get("source"), observed, state, graph_coverage)
}

fn validate_keys(
    keys: &[Value],
    graph_coverage: Option<&str>,
) -> Result<(usize, usize, usize), JsonError> {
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
        validate_key(key, graph_coverage)?;
        validate_key_amounts(key)?;
        counts.0 = checked_count_sum(counts.0, observed)?;
        counts.1 = checked_count_sum(counts.1, matched)?;
        counts.2 = checked_count_sum(counts.2, unresolved)?;
    }
    Ok(counts)
}

fn validate_key(key: &Map<String, Value>, graph_coverage: Option<&str>) -> Result<(), JsonError> {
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
    if !state_matches_counts(state, observed, unresolved, graph_coverage) {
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
    graph_coverage: Option<&str>,
) -> Result<(), JsonError> {
    match (observed, value) {
        (0, Some(Value::Null)) => Ok(()),
        (0, _) => Err(JsonError::InvalidField(
            "finance_attribution.complete_attribution",
        )),
        (_, Some(Value::Bool(complete)))
            if *complete == (unresolved == 0 && graph_coverage == Some("complete")) =>
        {
            Ok(())
        }
        _ => Err(JsonError::InvalidField(
            "finance_attribution.complete_attribution",
        )),
    }
}

fn state_matches_counts(
    state: &str,
    observed: usize,
    unresolved: usize,
    graph_coverage: Option<&str>,
) -> bool {
    match state {
        "unknown" => observed == 0,
        "partial" => observed > 0 && (unresolved > 0 || graph_coverage == Some("partial")),
        "complete" => observed > 0 && unresolved == 0 && graph_coverage == Some("complete"),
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
    graph_coverage: Option<&str>,
) -> Result<(), JsonError> {
    let mut expected = BTreeMap::new();
    for key in keys {
        let key = key
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.keys[]"))?;
        let currency = required_string(key, "currency")?;
        let total = expected
            .entry(currency)
            .or_insert_with(ExpectedTotal::default);
        total.observed_lines =
            checked_count_sum(total.observed_lines, bounded_count(key, "observed_lines")?)?;
        total.matched_lines =
            checked_count_sum(total.matched_lines, bounded_count(key, "matched_lines")?)?;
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
            || !state_matches_counts(state, observed, unresolved, graph_coverage)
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

fn compute_total_json(total: &super::finance::FinanceComputeTotal) -> Value {
    json!({
        "currency": String::from_utf8_lossy(&total.currency).into_owned(),
        "state": coverage_state(total.state),
        "observed_lines": total.observed_lines,
        "matched_lines": total.matched_lines,
        "unresolved_lines": total.unresolved_lines,
        "observed_scaled_units": total.observed.to_string(),
        "matched_scaled_units": total.matched.to_string(),
        "unresolved_scaled_units": total.unresolved.to_string(),
    })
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
    let mut encoded = json!({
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
    });
    if let Some(product) = key.product
        && let Some(slot) = encoded.as_object_mut()
    {
        slot.insert(
            "product".to_owned(),
            Value::String(product.as_str().to_owned()),
        );
    }
    encoded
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

fn self_evidencing_annualization(annualization: &Annualization<'_>) -> bool {
    let Annualization::Series(series) = annualization else {
        return true;
    };
    series.iter().all(|entry| {
        let SeriesAnnualization::Estimate(estimate) = entry else {
            return true;
        };
        let currency = estimate.source_total().currency();
        estimate.annualized().currency() == currency
            && estimate.periods().len() == usize::from(estimate.months())
            && estimate.periods().iter().all(|period| {
                period.observed().currency() == currency
                    && period.destination() == currency
                    && period.fx_rate_scaled_units() == FX_SCALE
            })
    })
}

fn annualization_json(annualization: &Annualization<'_>) -> Value {
    match annualization {
        Annualization::Unavailable(reason) => json!({
            "kind": "unavailable",
            "reason": annualization_unavailable(*reason),
        }),
        Annualization::Series(series) => json!({
            "kind": "series",
            "series": series.iter().map(series_annualization_json).collect::<Vec<_>>(),
        }),
    }
}

fn series_annualization_json(series: &SeriesAnnualization<'_>) -> Value {
    match series {
        SeriesAnnualization::Estimate(estimate) => json!({
            "kind": "estimate",
            "scope": scope_json(estimate.scope()),
            "window": window_json(estimate.window()),
            "source_total_scaled_units": estimate.source_total().scaled_units().to_string(),
            "source_currency": String::from_utf8_lossy(&estimate.source_total().currency().code()),
            "annualized_scaled_units": estimate.annualized().scaled_units().to_string(),
            "annualized_currency": String::from_utf8_lossy(&estimate.annualized().currency().code()),
            "months": estimate.months(),
        }),
        SeriesAnnualization::Unavailable { scope, reason } => json!({
            "kind": "unavailable",
            "scope": scope_json(*scope),
            "reason": series_unavailable(*reason),
        }),
        SeriesAnnualization::Incomparable { scope, reason } => json!({
            "kind": "incomparable",
            "scope": scope_json(*scope),
            "reason": series_unavailable(*reason),
        }),
    }
}

fn scope_json(scope: TrendScope<'_>) -> Value {
    json!({
        "payer_account": scope.payer_account(),
        "usage_account": scope.usage_account(),
        "region": scope.region(),
        "service": scope.service(),
        "usage": scope.usage(),
        "resource_id": scope.resource_id(),
        "currency": String::from_utf8_lossy(&scope.currency().code()),
    })
}

fn window_json(window: ObservationWindow<'_>) -> Value {
    json!({
        "start_year": window.start().year(),
        "start_month": window.start().month(),
        "end_year": window.end().year(),
        "end_month": window.end().month(),
    })
}

fn annualization_unavailable(reason: AnnualizationUnavailable) -> &'static str {
    match reason {
        AnnualizationUnavailable::EmptyTrend => "empty_trend",
        AnnualizationUnavailable::InvalidWindow => "invalid_window",
        AnnualizationUnavailable::InputTooLarge => "input_too_large",
        AnnualizationUnavailable::AllocationFailure => "allocation_failure",
    }
}

fn series_unavailable(reason: SeriesUnavailable) -> &'static str {
    match reason {
        SeriesUnavailable::IncompleteWindow => "incomplete_window",
        SeriesUnavailable::MissingFxRate => "missing_fx_rate",
        SeriesUnavailable::FxScopeMismatch => "fx_scope_mismatch",
        SeriesUnavailable::FxPeriodMismatch => "fx_period_mismatch",
        SeriesUnavailable::ConflictingFxRate => "conflicting_fx_rate",
        SeriesUnavailable::InvalidFxRate => "invalid_fx_rate",
        SeriesUnavailable::UnsupportedCurrency => "unsupported_currency",
        SeriesUnavailable::Overflow => "overflow",
        SeriesUnavailable::AllocationFailure => "allocation_failure",
    }
}

fn validate_annualization(value: Option<&Value>, keys: &[Value]) -> Result<(), JsonError> {
    let Some(value) = value else {
        return Ok(());
    };
    let object = value
        .as_object()
        .ok_or(JsonError::InvalidField("finance_attribution.annualization"))?;
    match required_string(object, "kind")? {
        "unavailable" => {
            if matches!(
                required_string(object, "reason")?,
                "empty_trend" | "invalid_window" | "input_too_large" | "allocation_failure"
            ) {
                Ok(())
            } else {
                Err(JsonError::InvalidField(
                    "finance_attribution.annualization.reason",
                ))
            }
        }
        "series" => {
            let series = object
                .get("series")
                .and_then(Value::as_array)
                .filter(|series| {
                    series.len() <= crate::finance::annualized_cost::MAX_ANNUALIZED_SERIES
                })
                .ok_or(JsonError::InvalidField(
                    "finance_attribution.annualization.series",
                ))?;
            for entry in series {
                validate_series_annualization(entry, keys)?;
            }
            Ok(())
        }
        _ => Err(JsonError::InvalidField("finance_attribution.annualization")),
    }
}

fn validate_series_annualization(value: &Value, keys: &[Value]) -> Result<(), JsonError> {
    let object = value.as_object().ok_or(JsonError::InvalidField(
        "finance_attribution.annualization.series[]",
    ))?;
    let scope = required_object(object, "scope")?;
    validate_scope(scope)?;
    match required_string(object, "kind")? {
        "estimate" => validate_estimate(object, scope, keys),
        "unavailable" | "incomparable" => {
            if matches!(
                required_string(object, "reason")?,
                "incomplete_window"
                    | "missing_fx_rate"
                    | "fx_scope_mismatch"
                    | "fx_period_mismatch"
                    | "conflicting_fx_rate"
                    | "invalid_fx_rate"
                    | "unsupported_currency"
                    | "overflow"
                    | "allocation_failure"
            ) {
                Ok(())
            } else {
                Err(JsonError::InvalidField(
                    "finance_attribution.annualization.series[].reason",
                ))
            }
        }
        _ => Err(JsonError::InvalidField(
            "finance_attribution.annualization.series[]",
        )),
    }
}

fn validate_scope(scope: &Map<String, Value>) -> Result<(), JsonError> {
    for field in ["payer_account", "region", "service", "usage"] {
        required_string(scope, field)?;
    }
    for field in ["usage_account", "resource_id"] {
        if !matches!(scope.get(field), Some(Value::Null | Value::String(_))) {
            return Err(JsonError::InvalidField(
                "finance_attribution.annualization.scope",
            ));
        }
    }
    if !matches!(required_string(scope, "currency")?, "USD" | "EUR") {
        return Err(JsonError::InvalidField(
            "finance_attribution.annualization.scope.currency",
        ));
    }
    Ok(())
}

fn validate_estimate(
    object: &Map<String, Value>,
    scope: &Map<String, Value>,
    keys: &[Value],
) -> Result<(), JsonError> {
    let source_currency = required_string(object, "source_currency")?;
    let annualized_currency = required_string(object, "annualized_currency")?;
    if source_currency != required_string(scope, "currency")?
        || !matches!(annualized_currency, "USD" | "EUR")
    {
        return Err(JsonError::InvalidField(
            "finance_attribution.annualization.currency",
        ));
    }
    let source_total = signed_amount(object, "source_total_scaled_units")?;
    let annualized = signed_amount(object, "annualized_scaled_units")?;
    if annualized_currency != source_currency {
        return Err(JsonError::InvalidField(
            "finance_attribution.annualization.currency",
        ));
    }
    let months = object
        .get("months")
        .and_then(Value::as_u64)
        .and_then(|months| u8::try_from(months).ok())
        .filter(|months| (1..=12).contains(months))
        .ok_or(JsonError::InvalidField(
            "finance_attribution.annualization.months",
        ))?;
    let window = required_object(object, "window")?;
    let (periods, observed_total) = validate_observed_window(window, months, scope, keys)?;
    let recompute_matches = periods
        .get(..usize::from(months))
        .map(|window| recompute_annualized_units(window, months) == Some(annualized))
        .unwrap_or(false);
    if observed_total != source_total || !recompute_matches {
        return Err(JsonError::InvalidField(
            "finance_attribution.annualization.amount",
        ));
    }
    Ok(())
}

fn validate_observed_window(
    window: &Map<String, Value>,
    months: u8,
    scope: &Map<String, Value>,
    keys: &[Value],
) -> Result<([(i128, i128); 12], i128), JsonError> {
    let mut periods = [(0, FX_SCALE); 12];
    let mut observed_total = 0i128;
    let (start_year, start_month) = window_period(window, "start_year", "start_month")?;
    let (end_year, end_month) = window_period(window, "end_year", "end_month")?;
    let window_error = || JsonError::InvalidField("finance_attribution.annualization.window");
    let start = start_year
        .checked_mul(12)
        .and_then(|value| {
            start_month
                .checked_sub(1)
                .and_then(|month| value.checked_add(month))
        })
        .ok_or_else(window_error)?;
    let end = end_year
        .checked_mul(12)
        .and_then(|value| {
            end_month
                .checked_sub(1)
                .and_then(|month| value.checked_add(month))
        })
        .ok_or_else(window_error)?;
    if end < start
        || end.checked_sub(start).and_then(|span| span.checked_add(1)) != Some(u32::from(months))
    {
        return Err(window_error());
    }
    for offset in 0..u32::from(months) {
        let period = start.checked_add(offset).ok_or_else(window_error)?;
        let year = period.checked_div(12).ok_or_else(window_error)?;
        let month = period
            .checked_rem(12)
            .and_then(|remainder| remainder.checked_add(1))
            .ok_or_else(window_error)?;
        let slot =
            periods
                .get_mut(usize::try_from(offset).map_err(|_| {
                    JsonError::InvalidField("finance_attribution.annualization.window")
                })?)
                .ok_or(JsonError::InvalidField(
                    "finance_attribution.annualization.window",
                ))?;
        let mut matched: Option<&Map<String, Value>> = None;
        for key in keys {
            let Some(object) = key.as_object() else {
                return Err(JsonError::InvalidField(
                    "finance_attribution.annualization.coverage",
                ));
            };
            let in_window = key_scope_matches(key, scope)
                && object.get("period_year").and_then(Value::as_u64) == Some(u64::from(year))
                && object.get("period_month").and_then(Value::as_u64) == Some(u64::from(month));
            if !in_window {
                continue;
            }
            if matched.replace(object).is_some() {
                return Err(JsonError::InvalidField(
                    "finance_attribution.annualization.coverage",
                ));
            }
        }
        let Some(key) = matched else {
            return Err(JsonError::InvalidField(
                "finance_attribution.annualization.coverage",
            ));
        };
        let state = key.get("state").and_then(Value::as_str);
        if state != Some("complete") {
            return Err(JsonError::InvalidField(
                "finance_attribution.annualization.coverage",
            ));
        }
        let observed = signed_amount(key, "observed_scaled_units")?;
        *slot = (observed, FX_SCALE);
        observed_total = observed_total
            .checked_add(observed)
            .ok_or(JsonError::InvalidField(
                "finance_attribution.annualization.amount",
            ))?;
    }
    Ok((periods, observed_total))
}

fn window_period(
    window: &Map<String, Value>,
    year_field: &'static str,
    month_field: &'static str,
) -> Result<(u32, u32), JsonError> {
    let year = window
        .get(year_field)
        .and_then(Value::as_u64)
        .and_then(|year| u32::try_from(year).ok())
        .ok_or(JsonError::InvalidField(
            "finance_attribution.annualization.window",
        ))?;
    let month = window
        .get(month_field)
        .and_then(Value::as_u64)
        .and_then(|month| u32::try_from(month).ok())
        .filter(|month| (1..=12).contains(month))
        .ok_or(JsonError::InvalidField(
            "finance_attribution.annualization.window",
        ))?;
    Ok((year, month))
}

fn key_scope_matches(key: &Value, scope: &Map<String, Value>) -> bool {
    [
        "payer_account",
        "usage_account",
        "region",
        "service",
        "usage",
        "resource_id",
        "currency",
    ]
    .iter()
    .all(|field| key.get(*field) == scope.get(*field))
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
    if is_compute_report(report) {
        write_field(
            writer,
            "totals",
            &json!(
                report
                    .compute_totals
                    .iter()
                    .map(compute_total_json)
                    .collect::<Vec<_>>()
            ),
            true,
        )?;
    } else {
        write_totals(writer, report.totals())?;
    }
    write_field(writer, "source", &source_json(report.source()), true)?;
    write_field(writer, "state", &json!(coverage_state(report.state)), true)?;
    if let Some(annualization) = report
        .annualization()
        .filter(|annualization| self_evidencing_annualization(annualization))
    {
        write_field(
            writer,
            "annualization",
            &annualization_json(annualization),
            true,
        )?;
    }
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
