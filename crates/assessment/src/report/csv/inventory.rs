use crate::evidence::view::MAX_RESOURCE_COVERAGE;
use crate::report::redaction::{SafeResourceRow, ShareSafeReport};
use thiserror::Error;

use super::field::{self, FieldError};

mod decision;

pub const MAX_INVENTORY_CSV_RESOURCES: usize = MAX_RESOURCE_COVERAGE;
pub const MAX_INVENTORY_CSV_OUTPUT_BYTES: usize = 64 * 1024 * 1024;
pub const INVENTORY_CSV_HEADER: &str =
    "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n";
const INVENTORY_CSV_COLUMNS: usize = 7;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum InventoryCsvError {
    #[error("share-safe report has no inventory section")]
    MissingInventorySection,
    #[error("inventory CSV output exceeds its byte limit")]
    OutputTooLarge,
    #[error("inventory CSV appended size disagrees with its checked measurement")]
    EncodedLengthMismatch,
    #[error("inventory CSV field encoding failed: {0}")]
    Field(#[from] FieldError),
}

pub fn encode_inventory_csv(report: &ShareSafeReport) -> Result<String, InventoryCsvError> {
    encode_inventory_csv_with_limit(report, MAX_INVENTORY_CSV_OUTPUT_BYTES)
}

pub fn encode_inventory_csv_with_limit(
    report: &ShareSafeReport,
    maximum_output_bytes: usize,
) -> Result<String, InventoryCsvError> {
    let output_limit = maximum_output_bytes.min(MAX_INVENTORY_CSV_OUTPUT_BYTES);
    if decision::admitted_output_length(INVENTORY_CSV_HEADER.len(), 0, output_limit).is_none() {
        return Err(InventoryCsvError::OutputTooLarge);
    }
    let mut sections = report.sections();
    let section = sections
        .find(|section| section.id() == Some("inventory"))
        .ok_or(InventoryCsvError::MissingInventorySection)?;
    let status_code = coverage_code(section.status());
    let status = coverage_text(status_code);
    let (capacity, resource_count) = output_capacity(report, status_code, output_limit)?;
    let mut output = String::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| InventoryCsvError::Field(FieldError::Allocation))?;
    output.push_str(INVENTORY_CSV_HEADER);

    if resource_count == 0 {
        if decision::section_status_requires_row(status_code) {
            append_record(&mut output, &empty_fields(status), output_limit)?;
        }
        return checked_output(output, capacity, output_limit);
    }
    for resource in report.resources_for_section("inventory") {
        append_record(&mut output, &resource_fields(&resource), output_limit)?;
    }
    if decision::section_status_requires_row(status_code) {
        append_record(&mut output, &empty_fields(status), output_limit)?;
    }
    checked_output(output, capacity, output_limit)
}

fn checked_output(
    output: String,
    expected_bytes: usize,
    output_limit: usize,
) -> Result<String, InventoryCsvError> {
    let within_limit = decision::admitted_output_length(output.len(), 0, output_limit).is_some();
    if !within_limit {
        return Err(InventoryCsvError::OutputTooLarge);
    }
    if output.len() != expected_bytes {
        return Err(InventoryCsvError::EncodedLengthMismatch);
    }
    Ok(output)
}

fn output_capacity(
    report: &ShareSafeReport,
    status_code: u8,
    output_limit: usize,
) -> Result<(usize, usize), InventoryCsvError> {
    let mut resources = report.inventory_resources();
    let mut row_count = 0usize;
    let mut records = 0usize;
    for resource in &mut resources {
        row_count = decision::admitted_output_length(row_count, 1, MAX_INVENTORY_CSV_RESOURCES)
            .ok_or(InventoryCsvError::OutputTooLarge)?;
        records = decision::admitted_output_length(
            records,
            record_len(&resource_fields(&resource))?,
            output_limit,
        )
        .ok_or(InventoryCsvError::OutputTooLarge)?;
    }
    if decision::section_status_requires_row(status_code) {
        records = decision::admitted_output_length(
            records,
            record_len(&empty_fields(coverage_text(status_code)))?,
            output_limit,
        )
        .ok_or(InventoryCsvError::OutputTooLarge)?;
    }
    let capacity =
        decision::admitted_output_length(INVENTORY_CSV_HEADER.len(), records, output_limit)
            .ok_or(InventoryCsvError::OutputTooLarge)?;
    Ok((capacity, row_count))
}

fn resource_fields<'a>(resource: &'a SafeResourceRow<'_>) -> [CsvField<'a>; INVENTORY_CSV_COLUMNS] {
    [
        CsvField::Text(resource.account().map_or("", |value| value)),
        CsvField::Text(resource.resource_type().map_or("", |value| value)),
        CsvField::Text(resource.resource_id().map_or("", |value| value)),
        CsvField::Text(resource.region().map_or("", |value| value)),
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(resource_coverage_text(
            resource.eligibility(),
            resource.observed(),
        )),
    ]
}

fn empty_fields(status: &'static str) -> [CsvField<'static>; INVENTORY_CSV_COLUMNS] {
    [
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(""),
        CsvField::Text(status),
    ]
}

#[derive(Clone, Copy)]
enum CsvField<'a> {
    Text(&'a str),
}

impl<'a> CsvField<'a> {
    const fn as_text(self) -> &'a str {
        match self {
            Self::Text(value) => value,
        }
    }
}

fn record_len(fields: &[CsvField<'_>; INVENTORY_CSV_COLUMNS]) -> Result<usize, InventoryCsvError> {
    let values = fields.map(CsvField::as_text);
    field::encoded_record_len(&values).map_err(InventoryCsvError::Field)
}

fn append_record(
    output: &mut String,
    fields: &[CsvField<'_>; INVENTORY_CSV_COLUMNS],
    output_limit: usize,
) -> Result<(), InventoryCsvError> {
    let values = fields.map(CsvField::as_text);
    let measured_bytes = field::encoded_record_len(&values).map_err(InventoryCsvError::Field)?;
    if decision::admitted_output_length(output.len(), measured_bytes, output_limit).is_none() {
        return Err(InventoryCsvError::OutputTooLarge);
    }
    let start = output.len();
    field::append_record(output, &values).map_err(InventoryCsvError::Field)?;
    let appended_bytes = output
        .len()
        .checked_sub(start)
        .ok_or(InventoryCsvError::EncodedLengthMismatch)?;
    if appended_bytes != measured_bytes
        || decision::admitted_output_length(output.len(), 0, output_limit).is_none()
    {
        return Err(InventoryCsvError::EncodedLengthMismatch);
    }
    Ok(())
}

fn coverage_code(status: Option<&str>) -> u8 {
    decision::section_status_code(
        status == Some("complete"),
        status == Some("partial"),
        status == Some("unavailable"),
    )
}

fn coverage_text(status_code: u8) -> &'static str {
    decision::section_status_text(status_code)
}

fn resource_coverage_text(eligibility: Option<&str>, observed: Option<bool>) -> &'static str {
    match decision::resource_is_complete(
        matches!(eligibility, Some("eligible" | "default_resource")),
        observed == Some(true),
    ) {
        true => "complete",
        false => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CsvField, INVENTORY_CSV_COLUMNS, INVENTORY_CSV_HEADER, InventoryCsvError,
        MAX_INVENTORY_CSV_OUTPUT_BYTES, MAX_INVENTORY_CSV_RESOURCES, append_record, coverage_code,
        coverage_text, record_len,
    };
    use proptest::prelude::*;

    #[test]
    fn section_status_code_keeps_status_row_semantics() {
        let cases = [
            (Some("complete"), 0u8),
            (Some("partial"), 1u8),
            (Some("unavailable"), 2u8),
            (Some("unknown"), 3u8),
            (None, 3u8),
        ];
        for (status, expected_code) in cases {
            let code = coverage_code(status);
            assert_eq!(code, expected_code);
            assert_eq!(coverage_text(code), status.unwrap_or("unknown"));
            assert_eq!(
                super::decision::section_status_requires_row(code),
                expected_code != 0
            );
        }
    }

    #[test]
    fn row_coverage_requires_known_eligibility_and_observation() {
        for (eligibility, observed, expected) in [
            (Some("eligible"), Some(true), "complete"),
            (Some("default_resource"), Some(true), "complete"),
            (Some("unknown"), Some(true), "unknown"),
            (Some("eligible"), Some(false), "unknown"),
            (Some("default_resource"), Some(false), "unknown"),
            (Some("unknown"), Some(false), "unknown"),
            (Some("eligible"), None, "unknown"),
            (Some("default_resource"), None, "unknown"),
            (None, Some(true), "unknown"),
            (Some("future_eligibility"), Some(true), "unknown"),
        ] {
            assert_eq!(
                super::resource_coverage_text(eligibility, observed),
                expected
            );
        }
    }

    #[test]
    fn production_resource_count_admission_accepts_exact_bound_and_rejects_one_over()
    -> Result<(), Box<dyn std::error::Error>> {
        let count_before_max = MAX_INVENTORY_CSV_RESOURCES
            .checked_sub(1)
            .ok_or_else(|| std::io::Error::other("resource count bound must be positive"))?;
        assert_eq!(
            super::decision::admitted_output_length(
                count_before_max,
                1,
                MAX_INVENTORY_CSV_RESOURCES,
            ),
            Some(MAX_INVENTORY_CSV_RESOURCES)
        );
        assert!(
            super::decision::admitted_output_length(
                MAX_INVENTORY_CSV_RESOURCES,
                1,
                MAX_INVENTORY_CSV_RESOURCES,
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn production_output_budget_arithmetic_accepts_exact_64_mib_and_rejects_one_over()
    -> Result<(), Box<dyn std::error::Error>> {
        let fields = [CsvField::Text("x"); INVENTORY_CSV_COLUMNS];
        let record_bytes = record_len(&fields)?;
        let existing_bytes = MAX_INVENTORY_CSV_OUTPUT_BYTES
            .checked_sub(record_bytes)
            .ok_or_else(|| std::io::Error::other("test record exceeds CSV output budget"))?;
        assert_eq!(
            super::decision::admitted_output_length(
                existing_bytes,
                record_bytes,
                MAX_INVENTORY_CSV_OUTPUT_BYTES,
            ),
            Some(MAX_INVENTORY_CSV_OUTPUT_BYTES)
        );
        let one_byte_over = existing_bytes
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("test boundary is not representable"))?;
        assert!(
            super::decision::admitted_output_length(
                one_byte_over,
                record_bytes,
                MAX_INVENTORY_CSV_OUTPUT_BYTES,
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn maximum_resource_identity_and_row_bounds_fit_global_output_budget()
    -> Result<(), Box<dyn std::error::Error>> {
        let identity_bytes = 12usize
            .checked_add(64)
            .and_then(|bytes| bytes.checked_add(256))
            .and_then(|bytes| bytes.checked_add(4096))
            .ok_or_else(|| std::io::Error::other("resource identity bound is not representable"))?;
        let escaped_identity_bytes = identity_bytes
            .checked_mul(2)
            .and_then(|bytes| bytes.checked_add(12))
            .ok_or_else(|| std::io::Error::other("escaped identity bound is not representable"))?;
        let row_bytes = escaped_identity_bytes
            .checked_add(8)
            .and_then(|bytes| bytes.checked_add("complete".len()))
            .ok_or_else(|| std::io::Error::other("CSV record bound is not representable"))?;
        let records_bytes = row_bytes
            .checked_mul(MAX_INVENTORY_CSV_RESOURCES)
            .ok_or_else(|| std::io::Error::other("aggregate CSV bound is not representable"))?;
        let maximum_report_bytes = INVENTORY_CSV_HEADER
            .len()
            .checked_add(records_bytes)
            .and_then(|bytes| bytes.checked_add(",,,,,,unavailable\r\n".len()))
            .ok_or_else(|| std::io::Error::other("maximum CSV bound is not representable"))?;
        assert!(maximum_report_bytes <= MAX_INVENTORY_CSV_OUTPUT_BYTES);
        Ok(())
    }

    #[test]
    fn record_admission_accepts_exact_cap_and_rejects_one_over_without_mutation()
    -> Result<(), Box<dyn std::error::Error>> {
        let fits = [CsvField::Text("x"); INVENTORY_CSV_COLUMNS];
        let fitting_len = record_len(&fits)?;
        let output_limit = fitting_len
            .checked_add(32)
            .ok_or_else(|| std::io::Error::other("test output limit is not representable"))?;
        let fit_prefix_bytes = output_limit
            .checked_sub(fitting_len)
            .ok_or_else(|| std::io::Error::other("fixed record exceeds output cap"))?;
        let mut fitting = String::new();
        fitting.try_reserve_exact(fit_prefix_bytes)?;
        fitting.push_str(&"x".repeat(fit_prefix_bytes));
        assert_eq!(append_record(&mut fitting, &fits, output_limit), Ok(()));
        assert_eq!(fitting.len(), output_limit);

        let rejected_prefix_bytes = fit_prefix_bytes
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("boundary prefix is not representable"))?;
        let mut rejected = String::new();
        rejected.try_reserve_exact(rejected_prefix_bytes)?;
        rejected.push_str(&"x".repeat(rejected_prefix_bytes));
        let before_length = rejected.len();
        let before_first = rejected.as_bytes().first().copied();
        let before_last = rejected.as_bytes().last().copied();
        assert_eq!(
            append_record(&mut rejected, &fits, output_limit),
            Err(InventoryCsvError::OutputTooLarge)
        );
        assert_eq!(rejected.len(), before_length);
        assert_eq!(rejected.as_bytes().first().copied(), before_first);
        assert_eq!(rejected.as_bytes().last().copied(), before_last);
        Ok(())
    }

    proptest! {
        #[test]
        fn measured_record_bytes_match_exact_appended_bytes(
            values in prop::array::uniform7(prop::collection::vec(any::<char>(), 0..256))
        ) {
            let [first, second, third, fourth, fifth, sixth, seventh] =
                values.map(String::from_iter);
            let fields: [CsvField<'_>; INVENTORY_CSV_COLUMNS] = [
                CsvField::Text(&first),
                CsvField::Text(&second),
                CsvField::Text(&third),
                CsvField::Text(&fourth),
                CsvField::Text(&fifth),
                CsvField::Text(&sixth),
                CsvField::Text(&seventh),
            ];
            let measured = record_len(&fields);
            let mut encoded = String::new();
            let appended = append_record(&mut encoded, &fields, MAX_INVENTORY_CSV_OUTPUT_BYTES);
            prop_assert_eq!(appended, Ok(()));
            prop_assert_eq!(measured, Ok(encoded.len()));
        }
    }
}
