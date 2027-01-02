use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use super::finance::{FinanceAttributionKey, FinanceAttributionReport, FinanceAttributionSource};
use super::json::{JsonError, Rows};
use crate::finance::account_allocation::exact_signed_sum;
use crate::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FX_SCALE, ObservationWindow, SeriesAnnualization,
    SeriesUnavailable, recompute_annualized_units,
};
use crate::finance::attribution_coverage::{AttributionCoverageState, attribution_state_for};
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification};
use crate::finance::cost_trend::TrendScope;
use crate::finance::cur_line::{month_from_ordinal, month_ordinal, month_valid};
use crate::finance::gpu_sagemaker_spend::{
    ComputeProduct, classify_codes, compute_service_code, gpu_usage_product_code,
    known_compute_service_code,
};

pub(super) fn serialize_report<S: Serializer>(
    report: &FinanceAttributionReport<'_>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(None)?;
    if let Some(annualization) = report
        .annualization()
        .filter(|value| self_evidencing_annualization(value))
    {
        map.serialize_entry("annualization", &AnnualizationJson(annualization))?;
    }
    map.serialize_entry("complete_attribution", &report.complete_attribution())?;
    map.serialize_entry(
        "evidence",
        &json!({
            "matched_lines": report.matched_lines(),
            "observed_lines": report.observed_lines(),
            "unresolved_lines": report.unresolved_lines(),
        }),
    )?;
    map.serialize_entry(
        "graph_coverage",
        &report.graph_coverage().map(crate::maps::coverage_label),
    )?;
    map.serialize_entry("keys", &Rows(report.keys(), key_json))?;
    map.serialize_entry("source", &SourceJson(report.source()))?;
    map.serialize_entry("state", coverage_state(report.state))?;
    if is_compute_report(report) {
        map.serialize_entry("totals", &Rows(&report.compute_totals, compute_total_json))?;
    } else {
        map.serialize_entry("totals", &Rows(report.totals(), total_json))?;
    }
    map.end()
}

pub(super) fn validate_compute(value: &Value) -> Result<(), JsonError> {
    validate(value).map_err(|error| match error {
        JsonError::InvalidField(field) if field.starts_with("finance_attribution") => {
            JsonError::InvalidField("compute_finance_attribution")
        }
        JsonError::InvalidRoot
        | JsonError::InvalidSchemaVersion
        | JsonError::UnsupportedSchemaVersion { .. }
        | JsonError::InvalidField(_)
        | JsonError::Allocation
        | JsonError::Serde(_) => error,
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
        &TotalCounts {
            observed,
            matched,
            unresolved,
        },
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

fn valid_usage_account(object: &Map<String, Value>) -> bool {
    match object.get("usage_account") {
        Some(Value::Null) => true,
        Some(Value::String(account)) => !account.is_empty(),
        _ => false,
    }
}

fn period_parts(
    object: &Map<String, Value>,
    year_field: &str,
    month_field: &str,
) -> Option<(u16, u8)> {
    let year = u16::try_from(object.get(year_field)?.as_u64()?).ok()?;
    let month = u8::try_from(object.get(month_field)?.as_u64()?).ok()?;
    month_valid(year, month).then_some((year, month))
}

fn validate_key(key: &Map<String, Value>, graph_coverage: Option<&str>) -> Result<(), JsonError> {
    for field in ["payer_account", "region", "service", "usage"] {
        required_string(key, field)?;
    }
    if !valid_usage_account(key) {
        return Err(JsonError::InvalidField("finance_attribution.usage_account"));
    }
    let currency = required_string(key, "currency")?;
    let resource = key
        .get("resource_id")
        .ok_or(JsonError::InvalidField("finance_attribution.resource_id"))?;
    let state = required_string(key, "state")?;
    if period_parts(key, "period_year", "period_month").is_none()
        || currency.len() != 3
        || !currency.bytes().all(|byte| byte.is_ascii_uppercase())
        || !(resource.is_null() || resource.is_string())
        || !matches!(state, "unknown" | "partial" | "complete")
    {
        return Err(JsonError::InvalidField("finance_attribution.key"));
    }
    if resource.is_null()
        && (bounded_count(key, "matched_lines")? != 0
            || signed_amount(key, "matched_scaled_units")? != 0)
    {
        return Err(JsonError::InvalidField("finance_attribution.resource_id"));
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
        let inner_file = file.as_object().ok_or(JsonError::InvalidField(
            "finance_attribution.source.files[]",
        ))?;
        validate_checksum(inner_file.get("checksum"))?;
        let rows = inner_file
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
        if previous.is_some_and(|item_previous| number <= item_previous) {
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
                .all(|byte| byte.as_u64().is_some_and(|item_value| item_value <= 255))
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
    coverage_state(attribution_state_for(
        graph_coverage == Some("complete"),
        observed,
        unresolved,
    )) == state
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

fn required_value<'a, T>(
    object: &'a Map<String, Value>,
    field: &'static str,
    parse: impl FnOnce(&'a Value) -> Option<T>,
    error: &'static str,
) -> Result<T, JsonError> {
    object
        .get(field)
        .and_then(parse)
        .ok_or(JsonError::InvalidField(error))
}

fn required_object<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a Map<String, Value>, JsonError> {
    required_value(
        object,
        field,
        Value::as_object,
        "finance_attribution.evidence",
    )
}

fn required_string<'a>(
    object: &'a Map<String, Value>,
    field: &'static str,
) -> Result<&'a str, JsonError> {
    required_value(object, field, Value::as_str, "finance_attribution.string")
}

#[derive(Default)]
struct ExpectedTotal {
    observed_lines: usize,
    matched_lines: usize,
    unresolved_lines: usize,
    amounts: Vec<[i128; 3]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TotalCounts {
    observed: usize,
    matched: usize,
    unresolved: usize,
}

impl TotalCounts {
    fn add(self, other: Self) -> Result<Self, JsonError> {
        Ok(Self {
            observed: checked_count_sum(self.observed, other.observed)?,
            matched: checked_count_sum(self.matched, other.matched)?,
            unresolved: checked_count_sum(self.unresolved, other.unresolved)?,
        })
    }
}

struct TotalsValidation<'a> {
    totals: &'a [Value],
    graph_coverage: Option<&'a str>,
    expected: BTreeMap<&'a str, ExpectedTotal>,
    published_counts: TotalCounts,
}

fn validate_totals(
    totals: &[Value],
    keys: &[Value],
    counts: &TotalCounts,
    graph_coverage: Option<&str>,
) -> Result<(), JsonError> {
    let expected = collect_expected_totals(keys)?;
    let mut validation = TotalsValidation {
        totals,
        graph_coverage,
        expected,
        published_counts: TotalCounts {
            observed: 0,
            matched: 0,
            unresolved: 0,
        },
    };
    validation.check_totals()?;
    if !validation.expected.is_empty() || validation.published_counts != *counts {
        return Err(JsonError::InvalidField("finance_attribution.totals"));
    }
    Ok(())
}

fn collect_expected_totals(keys: &[Value]) -> Result<BTreeMap<&str, ExpectedTotal>, JsonError> {
    if keys.len() > crate::finance::bill::MAX_BILL_LINES {
        return Err(JsonError::InvalidField("finance_attribution.totals"));
    }
    let mut expected = BTreeMap::new();
    for key in keys {
        let inner_key = key
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.keys[]"))?;
        let currency = required_string(inner_key, "currency")?;
        let total = expected
            .entry(currency)
            .or_insert_with(ExpectedTotal::default);
        total.observed_lines = checked_count_sum(
            total.observed_lines,
            bounded_count(inner_key, "observed_lines")?,
        )?;
        total.matched_lines = checked_count_sum(
            total.matched_lines,
            bounded_count(inner_key, "matched_lines")?,
        )?;
        total.unresolved_lines = checked_count_sum(
            total.unresolved_lines,
            bounded_count(inner_key, "unresolved_lines")?,
        )?;
        let amounts = [
            signed_amount(inner_key, "observed_scaled_units")?,
            signed_amount(inner_key, "matched_scaled_units")?,
            signed_amount(inner_key, "unresolved_scaled_units")?,
        ];
        total
            .amounts
            .try_reserve(1)
            .map_err(|_| JsonError::Allocation)?;
        total.amounts.push(amounts);
    }
    Ok(expected)
}

impl<'a> TotalsValidation<'a> {
    fn check_totals(&mut self) -> Result<(), JsonError> {
        if self.totals.len() != self.expected.len() {
            return Err(JsonError::InvalidField("finance_attribution.totals"));
        }
        for value in self.totals {
            self.check_total(value)?;
        }
        Ok(())
    }

    fn check_total(&mut self, value: &Value) -> Result<(), JsonError> {
        let total = value
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.totals[]"))?;
        let currency = required_string(total, "currency")?;
        let inner_expected = self
            .expected
            .remove(currency)
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?;
        let expected_amounts = expected_amounts(&inner_expected)?;
        let observed = bounded_count(total, "observed_lines")?;
        let matched = bounded_count(total, "matched_lines")?;
        let unresolved = bounded_count(total, "unresolved_lines")?;
        let observed_amount = signed_amount(total, "observed_scaled_units")?;
        let matched_amount = signed_amount(total, "matched_scaled_units")?;
        let unresolved_amount = signed_amount(total, "unresolved_scaled_units")?;
        let state = required_string(total, "state")?;
        if (observed, matched, unresolved)
            != (
                inner_expected.observed_lines,
                inner_expected.matched_lines,
                inner_expected.unresolved_lines,
            )
            || (observed_amount, matched_amount, unresolved_amount) != expected_amounts
            || matched_amount.checked_add(unresolved_amount) != Some(observed_amount)
            || matched.checked_add(unresolved) != Some(observed)
            || !state_matches_counts(state, observed, unresolved, self.graph_coverage)
        {
            return Err(JsonError::InvalidField("finance_attribution.totals[]"));
        }
        self.published_counts = self.published_counts.add(TotalCounts {
            observed,
            matched,
            unresolved,
        })?;
        Ok(())
    }
}

fn expected_amounts(expected: &ExpectedTotal) -> Result<(i128, i128, i128), JsonError> {
    Ok((
        exact_signed_sum(expected.amounts.iter().map(|[observed, _, _]| *observed))
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?,
        exact_signed_sum(expected.amounts.iter().map(|[_, matched, _]| *matched))
            .ok_or(JsonError::InvalidField("finance_attribution.totals"))?,
        exact_signed_sum(
            expected
                .amounts
                .iter()
                .map(|[_, _, unresolved]| *unresolved),
        )
        .ok_or(JsonError::InvalidField("finance_attribution.totals"))?,
    ))
}

#[cfg(test)]
mod currency_total_tests {
    use super::{TotalCounts, Value, attribution_state_for, coverage_state, json, validate_totals};

    fn unresolved(currency: &str, amount: i128, count: usize) -> Value {
        json!({
            "currency": currency,
            "state": coverage_state(attribution_state_for(true, count, count)),
            "observed_lines": count,
            "matched_lines": 0,
            "unresolved_lines": count,
            "observed_scaled_units": amount.to_string(),
            "matched_scaled_units": "0",
            "unresolved_scaled_units": amount.to_string(),
        })
    }

    #[test]
    fn currency_validation_is_independent_of_signed_prefix_order() {
        let max = i128::MAX;
        for amounts in [
            [max, 1, -max],
            [max, -max, 1],
            [1, max, -max],
            [1, -max, max],
            [-max, max, 1],
            [-max, 1, max],
        ] {
            let mut keys: Vec<_> = amounts.map(|value| unresolved("USD", value, 1)).into();
            keys.push(unresolved("EUR", 7, 1));
            let totals = [unresolved("USD", 1, 3), unresolved("EUR", 7, 1)];
            let counts = TotalCounts {
                observed: 4,
                matched: 0,
                unresolved: 4,
            };
            assert!(validate_totals(&totals, &keys, &counts, Some("complete")).is_ok());
            let wrong = [unresolved("USD", 2, 3), unresolved("EUR", 7, 1)];
            assert!(validate_totals(&wrong, &keys, &counts, Some("complete")).is_err());
            let mismatched = TotalCounts {
                observed: 3,
                matched: 0,
                unresolved: 3,
            };
            assert!(validate_totals(&totals, &keys, &mismatched, Some("complete")).is_err());
        }
        let keys = [unresolved("USD", max, 1), unresolved("USD", 1, 1)];
        let totals = [unresolved("USD", max, 2)];
        let counts = TotalCounts {
            observed: 2,
            matched: 0,
            unresolved: 2,
        };
        assert!(validate_totals(&totals, &keys, &counts, Some("complete")).is_err());
    }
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

struct SourceJson<'a>(&'a FinanceAttributionSource);

impl Serialize for SourceJson<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self.0 {
            FinanceAttributionSource::Reconciled {
                status,
                qualification,
                graph_coverage: graph,
                provisional,
                files,
            } => {
                map.serialize_entry("files", &Rows(files, source_file_json))?;
                map.serialize_entry("graph_coverage", crate::maps::coverage_label(*graph))?;
                map.serialize_entry("kind", "reconciled")?;
                map.serialize_entry("provisional", provisional)?;
                map.serialize_entry("qualification", qualification_status(*qualification))?;
                map.serialize_entry("status", calculation_status(*status))?;
            }
            FinanceAttributionSource::ObservedEmpty { file_id, checksum } => {
                map.serialize_entry("checksum", checksum)?;
                map.serialize_entry("file_id", file_id)?;
                map.serialize_entry("kind", "observed_empty")?;
            }
        }
        map.end()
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

struct AnnualizationJson<'a, 'data>(&'a Annualization<'data>);

impl Serialize for AnnualizationJson<'_, '_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self.0 {
            Annualization::Unavailable(reason) => {
                map.serialize_entry("kind", "unavailable")?;
                map.serialize_entry("reason", annualization_unavailable(*reason))?;
            }
            Annualization::Series(series) => {
                map.serialize_entry("kind", "series")?;
                map.serialize_entry("series", &Rows(series, series_annualization_json))?;
            }
        }
        map.end()
    }
}

fn series_annualization_json(series: &SeriesAnnualization<'_>) -> Value {
    match series {
        SeriesAnnualization::Estimate(estimate) => json!({
            "kind": "estimate",
            "scope": scope_json(&estimate.scope()),
            "window": window_json(&estimate.window()),
            "source_total_scaled_units": estimate.source_total().scaled_units().to_string(),
            "source_currency": String::from_utf8_lossy(&estimate.source_total().currency().code()),
            "annualized_scaled_units": estimate.annualized().scaled_units().to_string(),
            "annualized_currency": String::from_utf8_lossy(&estimate.annualized().currency().code()),
            "months": estimate.months(),
        }),
        SeriesAnnualization::Unavailable { scope, reason } => json!({
            "kind": "unavailable",
            "scope": scope_json(scope),
            "reason": series_unavailable(*reason),
        }),
        SeriesAnnualization::Incomparable { scope, reason } => json!({
            "kind": "incomparable",
            "scope": scope_json(scope),
            "reason": series_unavailable(*reason),
        }),
    }
}

fn scope_json(scope: &TrendScope<'_>) -> Value {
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

fn window_json(window: &ObservationWindow<'_>) -> Value {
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
    let Some(present_value) = value else {
        return Ok(());
    };
    let object = present_value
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
    if !valid_usage_account(scope)
        || !matches!(
            scope.get("resource_id"),
            Some(Value::Null | Value::String(_))
        )
    {
        return Err(JsonError::InvalidField(
            "finance_attribution.annualization.scope",
        ));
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
        .is_some_and(|item_window| {
            recompute_annualized_units(item_window, months) == Some(annualized)
        });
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
    let window_error = || JsonError::InvalidField("finance_attribution.annualization.window");
    let ordinal = |year_field: &str, month_field: &str| {
        period_parts(window, year_field, month_field)
            .and_then(|(year, month)| month_ordinal(year, month))
            .ok_or_else(window_error)
    };
    let start = ordinal("start_year", "start_month")?;
    let end = ordinal("end_year", "end_month")?;
    if end.checked_sub(start).and_then(|span| span.checked_add(1)) != Some(u32::from(months)) {
        return Err(window_error());
    }
    let observed_periods = periods
        .get_mut(..usize::from(months))
        .ok_or_else(window_error)?;
    for (slot, period) in observed_periods.iter_mut().zip(start..=end) {
        let (year, month) = month_from_ordinal(period).ok_or_else(window_error)?;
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
    }
    let observed_total = exact_signed_sum(observed_periods.iter().map(|(amount, _)| *amount))
        .ok_or(JsonError::InvalidField(
            "finance_attribution.annualization.amount",
        ))?;
    Ok((periods, observed_total))
}

#[cfg(test)]
mod observed_window_tests {
    use super::{JsonError, Map, Value, json, validate_observed_window};

    fn scope() -> Value {
        json!({
            "payer_account": "123456789012",
            "usage_account": "123456789012",
            "region": "us-east-1",
            "service": "AmazonEC2",
            "usage": "Usage",
            "resource_id": "resource",
            "currency": "USD",
        })
    }

    fn observed_key(scope: &Map<String, Value>, year: u64, month: u8, amount: i128) -> Value {
        let mut key = scope.clone();
        key.insert("period_year".into(), json!(year));
        key.insert("period_month".into(), json!(month));
        key.insert("state".into(), json!("complete"));
        key.insert("observed_scaled_units".into(), json!(amount.to_string()));
        Value::Object(key)
    }

    #[test]
    fn observed_window_rejects_noncanonical_years_even_with_matching_keys() -> Result<(), JsonError>
    {
        let scope = scope();
        let invalid_field_scope = scope.as_object().ok_or(JsonError::InvalidField("scope"))?;
        for ((start_year, start_month), (end_year, end_month), valid) in [
            ((0, 1), (0, 2), false),
            ((0, 12), (1, 1), false),
            ((1, 1), (1, 2), true),
            ((9998, 12), (9999, 1), true),
            ((9999, 11), (9999, 12), true),
            ((9999, 12), (10000, 1), false),
            ((10000, 1), (10000, 2), false),
            ((u64::from(u32::MAX), 12), (u64::MAX, 1), false),
        ] {
            let window = json!({
                "start_year": start_year, "start_month": start_month,
                "end_year": end_year, "end_month": end_month,
            });
            let inner_window = window
                .as_object()
                .ok_or(JsonError::InvalidField("window"))?;
            let keys = [
                observed_key(invalid_field_scope, start_year, start_month, 1),
                observed_key(invalid_field_scope, end_year, end_month, 1),
            ];
            let result = validate_observed_window(inner_window, 2, invalid_field_scope, &keys);
            if valid {
                assert_eq!(result?.1, 2);
            } else {
                assert!(matches!(
                    result,
                    Err(JsonError::InvalidField(
                        "finance_attribution.annualization.window"
                    ))
                ));
            }
        }
        Ok(())
    }

    #[test]
    fn observed_months_use_the_exact_signed_net() -> Result<(), JsonError> {
        let scope = scope();
        let invalid_field_scope = scope.as_object().ok_or(JsonError::InvalidField("scope"))?;
        let window = json!({
            "start_year": 2026, "start_month": 1,
            "end_year": 2026, "end_month": 3,
        });
        let inner_window = window
            .as_object()
            .ok_or(JsonError::InvalidField("window"))?;
        let key = |month, amount| observed_key(invalid_field_scope, 2026, month, amount);
        let max = i128::MAX;
        let keys = [key(1, max), key(2, 1), key(3, -max)];
        let (_, net) = validate_observed_window(inner_window, 3, invalid_field_scope, &keys)?;
        assert_eq!(net, 1);
        let overflow = [key(1, max), key(2, 1), key(3, 0)];
        assert!(validate_observed_window(inner_window, 3, invalid_field_scope, &overflow).is_err());
        let missing = [key(1, max), key(3, -max)];
        assert!(validate_observed_window(inner_window, 3, invalid_field_scope, &missing).is_err());
        Ok(())
    }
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

#[cfg(test)]
mod tests {
    use super::{
        FinanceAttributionKey, JsonError, Value, attribution_state_for, json, key_json,
        validate_key, validate_scope,
    };

    fn attribution_key() -> FinanceAttributionKey<'static> {
        FinanceAttributionKey {
            payer_account: "123456789012",
            usage_account: None,
            region: "us-east-1",
            service: "AmazonEC2",
            usage: "Usage",
            product: None,
            period_year: 2026,
            period_month: 12,
            currency: *b"USD",
            resource_id: None,
            state: attribution_state_for(true, 1, 1),
            observed_lines: 1,
            matched_lines: 0,
            unresolved_lines: 1,
            observed: 1,
            matched: 0,
            unresolved: 1,
        }
    }

    #[test]
    fn attribution_keys_require_canonical_years_and_months() -> Result<(), JsonError> {
        let mut encoded = key_json(&attribution_key());
        let object = encoded
            .as_object_mut()
            .ok_or(JsonError::InvalidField("finance_attribution.key"))?;
        for (year, month, valid) in [
            (1_u64, 1, true),
            (9999, 12, true),
            (0, 12, false),
            (10000, 1, false),
            (u64::MAX, 1, false),
            (2026, 0, false),
            (2026, 13, false),
        ] {
            object.insert("period_year".into(), json!(year));
            object.insert("period_month".into(), json!(month));
            assert_eq!(validate_key(object, Some("complete")).is_ok(), valid);
        }
        Ok(())
    }

    #[test]
    fn optional_usage_account_round_trips_without_accepting_invalid_fields() -> Result<(), JsonError>
    {
        let mut key = attribution_key();
        let mut encoded = key_json(&key);
        let object = encoded
            .as_object_mut()
            .ok_or(JsonError::InvalidField("finance_attribution.key"))?;
        assert_eq!(object.get("usage_account"), Some(&Value::Null));
        validate_key(object, Some("complete"))?;
        validate_scope(object)?;
        object.remove("usage_account");
        assert!(validate_key(object, Some("complete")).is_err());
        assert!(validate_scope(object).is_err());
        for invalid in [Value::Bool(false), json!("")] {
            object.insert("usage_account".into(), invalid);
            assert!(validate_key(object, Some("complete")).is_err());
            assert!(validate_scope(object).is_err());
        }

        key.usage_account = Some("123456789012");
        let next_encoded = key_json(&key);
        let next_object = next_encoded
            .as_object()
            .ok_or(JsonError::InvalidField("finance_attribution.key"))?;
        validate_key(next_object, Some("complete"))?;
        validate_scope(next_object)?;
        Ok(())
    }
}
