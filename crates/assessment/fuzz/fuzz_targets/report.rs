#![no_main]
#![forbid(unsafe_code)]

use bytes::Bytes;
use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ObservationInput, ReasonCode,
};
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, ScopeExplanation,
    ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::json::{AssessmentJson, CoverageState, decode, encode};
use inventory_assessment::report::parquet::{
    ColumnType, MAX_PARQUET_BATCH_ROWS, ParquetResourceMetadata, ParquetRowsAudience,
    ParquetRowsError, ResourceIdentityMetadata, ResourceLifecycleMetadata, SchemaError,
    SchemaFamily, project_rows_for_audience_with_resource_metadata,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use libfuzzer_sys::fuzz_target;
use parquet::data_type::{ByteArray, ByteArrayType, FixedLenByteArray, Int32Type};
use parquet::errors::ParquetError;
use parquet::file::properties::WriterProperties;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::writer::SerializedRowGroupWriter;
use parquet::record::RowAccessor;
use parquet::schema::parser::parse_message_type;
use serde_json::Value;
use std::error::Error;
use std::io::{Cursor, Write};
use std::sync::Arc;

#[path = "report/ownership.rs"]
mod ownership;

const MAX_INPUT_BYTES: usize = 65_536;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const RESOURCE_ID: &str = "i-0abc1234";
const UNKNOWN_RESOURCE_ID: &str = "i-0unknown";
const SOURCE: &[u8] = b"inventory://report/fuzz";

fn fixture_resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("fixture account"),
        region: Region::parse("us-east-1").expect("fixture region"),
        kind: Kind::parse("AWS::EC2::Instance").expect("fixture kind"),
        id: ResourceId::parse(RESOURCE_ID).expect("fixture resource ID"),
    }
}

fn fixture_unknown_resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("fixture account"),
        region: Region::parse("us-east-1").expect("fixture region"),
        kind: Kind::parse("AWS::EC2::Instance").expect("fixture kind"),
        id: ResourceId::parse(UNKNOWN_RESOURCE_ID).expect("fixture resource ID"),
    }
}

fn fixture_scope(resource: Option<ResourceKey>) -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("fixture account"),
        Region::parse("us-east-1").expect("fixture region"),
        ServiceId::parse("ec2").expect("fixture service"),
        OperationId::parse("DescribeInstances").expect("fixture operation"),
        resource,
    )
    .expect("fixture scope")
}

fn fixture_finding() -> Finding {
    let mut log = FindingLog::new();
    log.record_observation(ObservationInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: RESOURCE_ID.as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        period: 17,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")
            .expect("fixture context"),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })
    .expect("fixture observation");
    *log.entries().first().expect("fixture finding")
}

fn encoded_fixture(partial: bool) -> String {
    let key = fixture_resource();
    let finding = fixture_finding();
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(&key, SOURCE)];
    let scope = fixture_scope(Some(key.clone()));
    let (status, outcome, denominator, explanation) = if partial {
        (
            SectionStatus::Partial,
            ScopeOutcome::Unobserved,
            ScopeDenominator::Unknown,
            Some(ScopeExplanation::new(
                ScopeOutcome::Unobserved,
                &scope,
                SOURCE,
                b"scope was not observed",
            )),
        )
    } else {
        (
            SectionStatus::Complete,
            ScopeOutcome::Complete,
            ScopeDenominator::Known { expected: 1 },
            None,
        )
    };
    let outcomes = [ScopeOutcomeEvidence::new(&scope, outcome, SOURCE)];
    let explanations: Vec<_> = explanation.into_iter().collect();
    let mut builder = ViewBuilder::new();
    builder
        .add_section(SectionInput {
            id: if partial {
                "partial-seed"
            } else {
                "complete-seed"
            },
            status,
            findings: &[&finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: denominator,
            scope_outcomes: &outcomes,
            source_links: &source_links,
            scope_explanations: &explanations,
            observed_at_ms: OBSERVED_AT_MS,
        })
        .expect("fixture section");
    encode(&builder.finish()).expect("fixture report")
}

fn assert_decoded_report(report: &AssessmentJson) {
    if report.is_green() {
        assert_eq!(report.coverage_state(), &CoverageState::Reported);
        assert!(!report.sections().is_empty());
        assert_ne!(
            report.extensions().get("has_rejected_sections"),
            Some(&Value::Bool(true))
        );
        assert!(
            report
                .sections()
                .iter()
                .all(|section| { section.get("is_green").and_then(Value::as_bool) == Some(true) })
        );
    }
    report
        .sections()
        .iter()
        .chain(report.historical_sections())
        .for_each(assert_section_consistency);
}

fn assert_section_consistency(section: &Value) {
    let coverage = section
        .get("coverage")
        .expect("validated section has coverage");
    let resources = coverage
        .get("resources")
        .and_then(Value::as_array)
        .expect("validated coverage has resources");
    let scopes = coverage
        .get("scopes")
        .and_then(Value::as_array)
        .expect("validated coverage has scopes");
    let resources_complete = assert_resource_denominators(coverage, resources);
    let scopes_complete = assert_scope_denominators(coverage, scopes);
    let coverage_complete =
        resources_complete && scopes_complete && count_unknown_resources(resources) == 0;
    assert_eq!(
        section.get("coverage_complete").and_then(Value::as_bool),
        Some(coverage_complete),
    );
    let green = section.get("is_green").and_then(Value::as_bool);
    let complete_status = section.get("status").and_then(Value::as_str) == Some("complete");
    assert_eq!(green, Some(complete_status));
    if green == Some(true) {
        assert!(coverage_complete);
        assert!(
            scopes
                .iter()
                .all(|scope| { scope.get("outcome").and_then(Value::as_str) == Some("complete") })
        );
        let findings = section
            .get("findings")
            .and_then(Value::as_array)
            .expect("validated section has findings");
        assert!(findings.iter().all(finding_evidence_complete));
        assert!(!resources.is_empty() || !scopes.is_empty() || !findings.is_empty());
    }
}

fn finding_evidence_complete(finding: &Value) -> bool {
    let Some(envelope) = finding.get("envelope") else {
        return false;
    };
    let Some(context) = envelope.get("context") else {
        return false;
    };
    let amount_state = envelope
        .get("amount_basis")
        .and_then(|amount| amount.get("state"))
        .and_then(Value::as_str);
    envelope.get("coverage").and_then(Value::as_str) == Some("fresh")
        && envelope.get("reason").and_then(Value::as_str) == Some("none")
        && matches!(amount_state, Some("known_zero" | "gross"))
        && context.get("eligibility").and_then(Value::as_str) == Some("eligible")
        && context
            .get("scope")
            .and_then(|scope| scope.get("state"))
            .and_then(Value::as_str)
            == Some("known")
}

fn assert_resource_denominators(coverage: &Value, resources: &[Value]) -> bool {
    assert_eq!(
        coverage.get("unknown_resources").and_then(Value::as_u64),
        Some(count_unknown_resources(resources)),
    );
    let mut complete = true;
    for (denominator, eligibility) in [
        ("eligible_resources", "eligible"),
        ("default_resources", "default_resource"),
    ] {
        let value = coverage
            .get(denominator)
            .expect("validated coverage has denominators");
        if value.get("state").and_then(Value::as_str) != Some("known") {
            complete = false;
            continue;
        }
        let claimed = value.get("eligible").and_then(Value::as_u64);
        let observed = value.get("observed").and_then(Value::as_u64);
        let row_count = count_resources(resources, eligibility, false);
        let observed_count = count_resources(resources, eligibility, true);
        assert_eq!(claimed, Some(row_count));
        assert_eq!(observed, Some(observed_count));
        complete &= claimed == observed;
    }
    complete
}

fn count_resources(resources: &[Value], eligibility: &str, observed_only: bool) -> u64 {
    u64::try_from(
        resources
            .iter()
            .filter(|resource| {
                resource.get("eligibility").and_then(Value::as_str) == Some(eligibility)
                    && (!observed_only
                        || resource.get("observed").and_then(Value::as_bool) == Some(true))
            })
            .count(),
    )
    .expect("bounded row count")
}

fn count_unknown_resources(resources: &[Value]) -> u64 {
    u64::try_from(
        resources
            .iter()
            .filter(|resource| {
                !matches!(
                    resource.get("eligibility").and_then(Value::as_str),
                    Some("eligible" | "default_resource")
                )
            })
            .count(),
    )
    .expect("bounded row count")
}

fn assert_scope_denominators(coverage: &Value, scopes: &[Value]) -> bool {
    let known = coverage
        .get("expected_scopes")
        .and_then(|value| value.get("state"))
        .and_then(Value::as_str)
        == Some("known");
    let expected = coverage
        .get("expected_scopes")
        .and_then(|value| value.get("expected"))
        .and_then(Value::as_u64);
    if let Some(expected) = expected {
        assert_eq!(u64::try_from(scopes.len()).ok(), Some(expected));
    }
    for (field, outcomes) in [
        ("complete_scopes", &["complete"][..]),
        ("partial_scopes", &["partial"][..]),
        (
            "unavailable_scopes",
            &["inaccessible", "unsupported", "failed"][..],
        ),
    ] {
        assert_eq!(
            coverage.get(field).and_then(Value::as_u64),
            Some(count_scopes(scopes, outcomes))
        );
    }
    assert_eq!(
        coverage.get("unknown_scopes").and_then(Value::as_u64),
        Some(count_unknown_scopes(scopes)),
    );
    known
        && expected == Some(count_scopes(scopes, &["complete"]))
        && count_unknown_scopes(scopes) == 0
}

fn count_scopes(scopes: &[Value], outcomes: &[&str]) -> u64 {
    u64::try_from(
        scopes
            .iter()
            .filter(|scope| {
                scope
                    .get("outcome")
                    .and_then(Value::as_str)
                    .is_some_and(|outcome| outcomes.contains(&outcome))
            })
            .count(),
    )
    .expect("bounded scope count")
}

fn count_unknown_scopes(scopes: &[Value]) -> u64 {
    u64::try_from(
        scopes
            .iter()
            .filter(|scope| {
                !matches!(
                    scope.get("outcome").and_then(Value::as_str),
                    Some("complete" | "partial" | "inaccessible" | "unsupported" | "failed")
                )
            })
            .count(),
    )
    .expect("bounded scope count")
}

fn assert_raw_extensions_match(left: &AssessmentJson, right: &AssessmentJson) {
    assert_eq!(
        left.raw_extensions().count(),
        right.raw_extensions().count()
    );
    assert_eq!(
        left.raw_extension_numbers().count(),
        right.raw_extension_numbers().count(),
    );
    for (key, raw) in left.raw_extensions() {
        let Some(roundtrip_raw) = right.raw_extension(key) else {
            assert!(false, "roundtrip extension is missing");
            return;
        };
        let Ok(left_value) = serde_json::from_str::<Value>(raw.get()) else {
            assert!(false, "source raw extension must remain valid JSON");
            return;
        };
        let Ok(right_value) = serde_json::from_str::<Value>(roundtrip_raw.get()) else {
            assert!(false, "roundtrip raw extension must remain valid JSON");
            return;
        };
        assert_eq!(left_value, right_value);
    }
    for (path, lexeme) in left.raw_extension_numbers() {
        assert_eq!(right.raw_extension_number(path), Some(lexeme));
    }
}

fn assert_reports_match(left: &AssessmentJson, right: &AssessmentJson) {
    assert_eq!(left.coverage_state(), right.coverage_state());
    assert_eq!(left.is_green(), right.is_green());
    assert_eq!(left.sections(), right.sections());
    assert_eq!(left.historical_sections(), right.historical_sections());
    assert_eq!(left.extensions(), right.extensions());
    assert_raw_extensions_match(left, right);
}

fn parquet_message(schema: inventory_assessment::report::parquet::Schema<'_>) -> String {
    let fields = schema
        .columns()
        .iter()
        .map(|column| {
            let repetition = if column.is_nullable() {
                "OPTIONAL"
            } else {
                "REQUIRED"
            };
            let (physical, logical) = match column.data_type() {
                ColumnType::Utf8 => ("BINARY", " (UTF8)"),
                ColumnType::Binary => ("BINARY", ""),
                ColumnType::FixedSizeBinary32 => ("FIXED_LEN_BYTE_ARRAY(32)", ""),
                ColumnType::Boolean => ("BOOLEAN", ""),
                ColumnType::UInt16 => ("INT32", " (UINT_16)"),
                ColumnType::UInt32 => ("INT32", " (UINT_32)"),
                ColumnType::UInt64 => ("INT64", " (UINT_64)"),
            };
            format!("{repetition} {physical} {}{logical};", column.name())
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("message report_resource {{ {fields} }}")
}

fn write_optional_strings<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[Option<&str>],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .filter_map(|value| value.map(ByteArray::from))
        .collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing string column".into()))?;
    column
        .typed::<ByteArrayType>()
        .write_batch(&encoded, Some(&definitions), None)?;
    column.close()
}

fn write_optional_u64s<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[Option<u64>],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .filter_map(|value| value.map(|number| i64::from_ne_bytes(number.to_ne_bytes())))
        .collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<parquet::data_type::Int64Type>()
        .write_batch(&encoded, Some(&definitions), None)?;
    column.close()
}
fn write_optional_bytes<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[Option<Vec<u8>>],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .filter_map(|value| {
            value
                .as_ref()
                .map(|bytes| ByteArray::from(bytes.as_slice()))
        })
        .collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing byte column".into()))?;
    column
        .typed::<ByteArrayType>()
        .write_batch(&encoded, Some(&definitions), None)?;
    column.close()
}

fn write_required_bytes<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[&[u8]],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|value| ByteArray::from(*value))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing byte column".into()))?;
    column
        .typed::<ByteArrayType>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_required_fixed32<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[[u8; 32]],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|value| FixedLenByteArray::from(value.to_vec()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing fixed binary column".into()))?;
    column
        .typed::<parquet::data_type::FixedLenByteArrayType>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_required_u16<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[u16],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|value| i32::from(*value))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<Int32Type>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_required_u64<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[u64],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|value| i64::from_ne_bytes(value.to_ne_bytes()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<parquet::data_type::Int64Type>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

struct FindingWireFields<'a> {
    section_id: &'a str,
    eligibility: Option<&'a str>,
    coverage_class: &'a str,
    reason_code: &'a str,
    amount_basis: &'a str,
    next_action: &'a str,
}

struct ResourceWireFields<'a> {
    section_id: &'a str,
    eligibility: Option<&'a str>,
}

struct ParquetWireFields<'a> {
    resources: Vec<ResourceWireFields<'a>>,
    findings: Vec<FindingWireFields<'a>>,
}

fn parquet_wire_fields(report: &Value) -> Result<ParquetWireFields<'_>, Box<dyn Error>> {
    let sections = report
        .get("sections")
        .and_then(Value::as_array)
        .ok_or("missing encoded sections")?;
    let mut resources = Vec::new();
    let mut findings = Vec::new();
    for section in sections {
        extend_resource_wire_fields(section, &mut resources)?;
        extend_finding_wire_fields(section, &mut findings)?;
    }
    Ok(ParquetWireFields {
        resources,
        findings,
    })
}

fn extend_resource_wire_fields<'a>(
    section: &'a Value,
    output: &mut Vec<ResourceWireFields<'a>>,
) -> Result<(), Box<dyn Error>> {
    let resources = section
        .get("coverage")
        .and_then(|coverage| coverage.get("resources"))
        .and_then(Value::as_array)
        .ok_or("missing encoded resource coverage")?;
    let section_id = encoded_string(section, "id")?;
    for resource in resources {
        output.push(ResourceWireFields {
            section_id,
            eligibility: encoded_eligibility(resource, "eligibility")?,
        });
    }
    Ok(())
}

fn extend_finding_wire_fields<'a>(
    section: &'a Value,
    output: &mut Vec<FindingWireFields<'a>>,
) -> Result<(), Box<dyn Error>> {
    let findings = section
        .get("findings")
        .and_then(Value::as_array)
        .ok_or("missing encoded findings")?;
    let section_id = encoded_string(section, "id")?;
    for finding in findings {
        let envelope = finding
            .get("envelope")
            .ok_or("missing encoded finding envelope")?;
        let amount_basis = envelope
            .get("amount_basis")
            .ok_or("missing encoded amount basis")?;
        output.push(FindingWireFields {
            section_id,
            eligibility: encoded_eligibility(
                envelope
                    .get("context")
                    .ok_or("missing encoded finding context")?,
                "eligibility",
            )?,
            coverage_class: encoded_string(envelope, "coverage")?,
            reason_code: encoded_string(envelope, "reason")?,
            amount_basis: encoded_string(amount_basis, "state")?,
            next_action: encoded_string(envelope, "next_action")?,
        });
    }
    Ok(())
}

fn encoded_string<'a>(value: &'a Value, field: &str) -> Result<&'a str, Box<dyn Error>> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing encoded string field {field}").into())
}
fn encoded_eligibility(value: &Value, field: &str) -> Result<Option<&'static str>, Box<dyn Error>> {
    match encoded_string(value, field)? {
        "unknown" => Ok(None),
        "eligible" => Ok(Some("eligible")),
        "default_resource" => Ok(Some("default_resource")),
        _ => Err(format!("invalid encoded eligibility field {field}").into()),
    }
}

fn write_finding_roundtrip(
    batch: &inventory_assessment::report::parquet::ParquetPrivateRowsBatch<'_>,
    wire_fields: &[FindingWireFields<'_>],
) -> Result<(), Box<dyn Error>> {
    let schema = batch.schema(SchemaFamily::Finding);
    if batch.finding_rows().len() > MAX_PARQUET_BATCH_ROWS {
        return Err("Parquet finding rows exceeded the batch row limit".into());
    }
    let message = parquet_message(schema);
    let schema = Arc::new(parse_message_type(&message)?);
    let properties = Arc::new(WriterProperties::builder().build());
    let mut writer = parquet::file::writer::SerializedFileWriter::new(
        Cursor::new(Vec::new()),
        schema,
        properties,
    )?;
    let mut group = writer.next_row_group()?;
    write_finding_columns(&mut group, batch.finding_rows(), wire_fields)?;
    group.close()?;
    let bytes = Bytes::from(writer.into_inner()?.into_inner());
    let rows = {
        let reader = SerializedFileReader::new(bytes)?;
        reader.get_row_iter(None)?.collect::<Result<Vec<_>, _>>()?
    };
    assert_finding_rows_roundtrip(&rows, batch, wire_fields)
}

fn write_finding_columns<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    rows: &[inventory_assessment::report::parquet::ParquetFindingRow<'_>],
    wire_fields: &[FindingWireFields<'_>],
) -> Result<(), ParquetError> {
    if rows.len() != wire_fields.len()
        || rows
            .iter()
            .zip(wire_fields)
            .any(|(row, wire)| row.section_id() != wire.section_id)
    {
        return Err(ParquetError::General(
            "finding wire oracle row mismatch".into(),
        ));
    }
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.resource_account_id()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.resource_region()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.resource_kind()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.resource_id()))
            .collect::<Vec<_>>(),
    )?;
    write_required_bytes(
        group,
        &rows.iter().map(|row| row.rule_id()).collect::<Vec<_>>(),
    )?;
    write_required_bytes(
        group,
        &rows
            .iter()
            .map(|row| row.rule_version())
            .collect::<Vec<_>>(),
    )?;
    write_required_bytes(
        group,
        &rows.iter().map(|row| row.subject_key()).collect::<Vec<_>>(),
    )?;
    write_required_fixed32(
        group,
        &rows.iter().map(|row| row.stable_id()).collect::<Vec<_>>(),
    )?;
    write_required_u64(
        group,
        &rows.iter().map(|row| row.period()).collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.coverage_class)
            .collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.reason_code)
            .collect::<Vec<_>>(),
    )?;
    write_required_u16(
        group,
        &rows
            .iter()
            .map(|row| row.confidence_permille())
            .collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.amount_basis)
            .collect::<Vec<_>>(),
    )?;
    write_optional_u64s(
        group,
        &rows
            .iter()
            .map(|row| row.amount_micros())
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.eligibility)
            .collect::<Vec<_>>(),
    )?;
    write_optional_bytes(
        group,
        &rows
            .iter()
            .map(|row| row.scope_id().map(|scope| scope.as_bytes().to_vec()))
            .collect::<Vec<_>>(),
    )?;
    write_required_bytes(
        group,
        &rows
            .iter()
            .map(|row| row.evidence_source())
            .collect::<Vec<_>>(),
    )?;
    write_required_u64(
        group,
        &rows
            .iter()
            .map(|row| row.observed_at_ms())
            .collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.next_action)
            .collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &rows.iter().map(|row| row.section_id()).collect::<Vec<_>>(),
    )
}

fn assert_finding_rows_roundtrip(
    actual: &[parquet::record::Row],
    batch: &inventory_assessment::report::parquet::ParquetPrivateRowsBatch<'_>,
    wire_fields: &[FindingWireFields<'_>],
) -> Result<(), Box<dyn Error>> {
    if actual.len() != batch.finding_rows().len() || actual.len() != wire_fields.len() {
        return Err("Parquet finding row count changed during roundtrip".into());
    }
    for ((row, expected), wire) in actual.iter().zip(batch.finding_rows()).zip(wire_fields) {
        assert_eq!(row.get_string(0)?, expected.resource_account_id());
        assert_eq!(row.get_string(1)?, expected.resource_region());
        assert_eq!(row.get_string(2)?, expected.resource_kind());
        assert_eq!(row.get_string(3)?, expected.resource_id());
        assert_eq!(row.get_bytes(4)?.data(), expected.rule_id());
        assert_eq!(row.get_bytes(5)?.data(), expected.rule_version());
        assert_eq!(row.get_bytes(6)?.data(), expected.subject_key());
        assert_eq!(row.get_bytes(7)?.data(), expected.stable_id());
        assert_eq!(row.get_ulong(8)?, expected.period());
        assert_eq!(row.get_string(9)?, wire.coverage_class);
        assert_eq!(row.get_string(10)?, wire.reason_code);
        assert_eq!(row.get_ushort(11)?, expected.confidence_permille());
        assert_eq!(row.get_string(12)?, wire.amount_basis);
        assert_optional_u64_roundtrip(row, 13, expected.amount_micros())?;
        assert_optional_string_roundtrip(row, 14, wire.eligibility)?;
        match expected.scope_id() {
            Some(value) => assert_eq!(row.get_bytes(15)?.data(), value.as_bytes()),
            None => assert!(row.is_null(15)?),
        }
        assert_eq!(row.get_bytes(16)?.data(), expected.evidence_source());
        assert_eq!(row.get_ulong(17)?, expected.observed_at_ms());
        assert_eq!(row.get_string(18)?, wire.next_action);
        assert_eq!(row.get_string(19)?, expected.section_id());
    }
    Ok(())
}

fn assert_optional_u64_roundtrip(
    row: &parquet::record::Row,
    column: usize,
    expected: Option<u64>,
) -> Result<(), Box<dyn Error>> {
    match expected {
        Some(value) => assert_eq!(row.get_ulong(column)?, value),
        None => assert!(row.is_null(column)?),
    }
    Ok(())
}

fn write_required_strings<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[&str],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|value| ByteArray::from(*value))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing string column".into()))?;
    column
        .typed::<ByteArrayType>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_required_bools<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[bool],
) -> Result<(), ParquetError> {
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing boolean column".into()))?;
    column
        .typed::<parquet::data_type::BoolType>()
        .write_batch(values, None, None)?;
    column.close()
}

fn write_resource_roundtrip(
    batch: &inventory_assessment::report::parquet::ParquetPrivateRowsBatch<'_>,
    wire_fields: &[ResourceWireFields<'_>],
) -> Result<(), Box<dyn Error>> {
    let schema = batch.schema(SchemaFamily::Resource);
    if batch.resource_rows().len() > MAX_PARQUET_BATCH_ROWS {
        return Err("Parquet resource rows exceeded the batch row limit".into());
    }
    let message = parquet_message(schema);
    let schema = Arc::new(parse_message_type(&message)?);
    let properties = Arc::new(WriterProperties::builder().build());
    let mut writer = parquet::file::writer::SerializedFileWriter::new(
        Cursor::new(Vec::new()),
        schema,
        properties,
    )?;
    let mut group = writer.next_row_group()?;
    let rows = batch.resource_rows();
    write_resource_columns(&mut group, rows, wire_fields)?;
    group.close()?;
    let bytes = Bytes::from(writer.into_inner()?.into_inner());
    let rows = {
        let reader = SerializedFileReader::new(bytes)?;
        reader.get_row_iter(None)?.collect::<Result<Vec<_>, _>>()?
    };
    assert_resource_rows_roundtrip(&rows, batch, wire_fields)
}

fn write_resource_columns<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    rows: &[inventory_assessment::report::parquet::ParquetResourceRow<'_>],
    wire_fields: &[ResourceWireFields<'_>],
) -> Result<(), ParquetError> {
    if rows.len() != wire_fields.len()
        || rows
            .iter()
            .zip(wire_fields)
            .any(|(row, wire)| row.section_id() != wire.section_id)
    {
        return Err(ParquetError::General(
            "resource wire oracle row mismatch".into(),
        ));
    }
    for index in 0..9 {
        if index == 7 {
            write_optional_u64s(
                group,
                &rows
                    .iter()
                    .map(|row| row.lifecycle_observed_at_ms())
                    .collect::<Vec<_>>(),
            )?;
        } else {
            let values = rows
                .iter()
                .zip(wire_fields)
                .map(|(row, wire)| match index {
                    0 => Some(row.account_id()),
                    1 => Some(row.region()),
                    2 => Some(row.kind()),
                    3 => Some(row.id()),
                    4 => row.owner(),
                    5 => row.ownership_status(),
                    6 => row.lifecycle_status(),
                    8 => wire.eligibility,
                    _ => None,
                })
                .collect::<Vec<_>>();
            write_optional_strings(group, &values)?;
        }
    }
    write_required_bools(
        group,
        &rows.iter().map(|row| row.observed()).collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &wire_fields
            .iter()
            .map(|wire| wire.section_id)
            .collect::<Vec<_>>(),
    )
}

fn assert_resource_rows_roundtrip(
    rows: &[parquet::record::Row],
    batch: &inventory_assessment::report::parquet::ParquetPrivateRowsBatch<'_>,
    wire_fields: &[ResourceWireFields<'_>],
) -> Result<(), Box<dyn Error>> {
    if rows.len() != batch.resource_rows().len() || rows.len() != wire_fields.len() {
        return Err("Parquet resource row count changed during roundtrip".into());
    }
    for ((actual, expected), wire) in rows.iter().zip(batch.resource_rows()).zip(wire_fields) {
        assert_parquet_resource_row(actual, expected, wire)?;
    }
    Ok(())
}

fn assert_parquet_resource_row(
    row: &parquet::record::Row,
    expected: &inventory_assessment::report::parquet::ParquetResourceRow<'_>,
    wire: &ResourceWireFields<'_>,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(row.get_string(0)?, expected.account_id());
    assert_eq!(row.get_string(1)?, expected.region());
    assert_eq!(row.get_string(2)?, expected.kind());
    assert_eq!(row.get_string(3)?, expected.id());
    assert_optional_string_roundtrip(row, 4, expected.owner())?;
    assert_optional_string_roundtrip(row, 5, expected.ownership_status())?;
    assert_optional_string_roundtrip(row, 6, expected.lifecycle_status())?;
    match expected.lifecycle_observed_at_ms() {
        Some(value) => assert_eq!(row.get_ulong(7)?, value),
        None => assert!(row.is_null(7)?),
    }
    assert_optional_string_roundtrip(row, 8, wire.eligibility)?;
    assert_eq!(row.get_bool(9)?, expected.observed());
    assert_eq!(row.get_string(10)?, wire.section_id);
    Ok(())
}

fn assert_optional_string_roundtrip(
    row: &parquet::record::Row,
    column: usize,
    expected: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    match expected {
        Some(value) => assert_eq!(row.get_string(column)?, value),
        None => assert!(row.is_null(column)?),
    }
    Ok(())
}

fn reject_mismatched_metadata_if_selected(
    view: &inventory_assessment::evidence::view::AssessmentView<'_>,
    key: &ResourceKey,
    unknown_metadata: ParquetResourceMetadata<'_>,
    input: &[u8],
) -> Result<(), Box<dyn Error>> {
    if input.first().is_some_and(|byte| byte & 1 == 1) {
        let invalid_metadata = [
            ParquetResourceMetadata::new(
                key,
                ResourceIdentityMetadata::new(
                    Some(key.account.as_str()),
                    Some(key.region.as_str()),
                    Some(key.kind.as_str()),
                    Some("i-mismatch"),
                ),
                ResourceLifecycleMetadata::new(None, None, None, None),
            ),
            unknown_metadata,
        ];
        assert!(matches!(
            project_rows_for_audience_with_resource_metadata(
                view,
                &invalid_metadata,
                ParquetRowsAudience::Private
            ),
            Err(ParquetRowsError::Schema(
                SchemaError::ResourceMetadataMismatch
            ))
        ));
    }
    Ok(())
}
fn exercise_parquet_roundtrip(input: &[u8]) -> Result<(), Box<dyn Error>> {
    let key = fixture_resource();
    let unknown_key = fixture_unknown_resource();
    let finding = fixture_finding();
    let findings = [&finding];
    let known_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let unknown_coverage = [ResourceCoverageEvidence::new(
        &unknown_key,
        Eligibility::Unknown,
        false,
        SOURCE,
    )];
    let known_links = [(&key, SOURCE)];
    let unknown_links = [(&unknown_key, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "parquet-fuzz",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &known_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &known_links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    builder.add_section(SectionInput {
        id: "unknown-fuzz",
        status: SectionStatus::Unknown,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &unknown_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &unknown_links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    let view = builder.finish();
    let owner: String = input
        .iter()
        .take(64)
        .map(|byte| char::from(b'a' + byte % 26))
        .collect();
    let valid_metadata = [
        ParquetResourceMetadata::new(
            &key,
            ResourceIdentityMetadata::new(
                Some(key.account.as_str()),
                Some(key.region.as_str()),
                Some(key.kind.as_str()),
                Some(key.id.as_str()),
            ),
            ResourceLifecycleMetadata::new(
                Some(if owner.is_empty() {
                    "fuzz-owner"
                } else {
                    &owner
                }),
                Some("owned"),
                Some("active"),
                Some(OBSERVED_AT_MS),
            ),
        ),
        ParquetResourceMetadata::new(
            &unknown_key,
            ResourceIdentityMetadata::new(None, None, None, None),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
    ];
    let accepted = project_rows_for_audience_with_resource_metadata(
        &view,
        &valid_metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(accepted.resource_rows().len(), 2);
    let [_, unknown_metadata] = valid_metadata;
    reject_mismatched_metadata_if_selected(&view, &key, unknown_metadata, input)?;
    let recovered = project_rows_for_audience_with_resource_metadata(
        &view,
        &valid_metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(recovered.resource_rows().len(), 2);
    assert_eq!(recovered.finding_rows().len(), 1);
    let encoded = encode(&view)?;
    let canonical_report: Value = serde_json::from_str(&encoded)?;
    let wire_fields = parquet_wire_fields(&canonical_report)?;
    write_resource_roundtrip(&recovered, &wire_fields.resources)?;
    write_finding_roundtrip(&recovered, &wire_fields.findings)?;
    Ok(())
}

fn exercise(input: &[u8]) {
    if input.len() > MAX_INPUT_BYTES {
        return;
    }
    if let Some((&0, payload)) = input.split_first() {
        exercise_parquet_roundtrip(payload)
            .expect("bounded fixture must roundtrip through Parquet");
        return;
    }
    let Ok(text) = std::str::from_utf8(input) else {
        return;
    };
    let Ok(report) = decode(text) else {
        return;
    };
    assert_decoded_report(&report);
    let Ok(canonical) = report.clone().into_json_string() else {
        assert!(false, "decoded report must serialize");
        return;
    };
    let Ok(roundtrip) = decode(&canonical) else {
        assert!(false, "serialized decoded report must decode");
        return;
    };
    assert_decoded_report(&roundtrip);
    assert_reports_match(&report, &roundtrip);
    let mut publication = inventory_assessment::report::json::AssessmentJsonPublication::new();
    let published = publication.republish(text);
    assert_eq!(published.ok(), Some(&report));
    let Some(publication_wire) = publication.published_json() else {
        assert!(false, "successful publication must expose canonical JSON");
        return;
    };
    assert_eq!(publication_wire, canonical);
    let Ok(publication_roundtrip) = decode(publication_wire) else {
        assert!(false, "published canonical report must decode");
        return;
    };
    let Some(published) = publication.published() else {
        assert!(false, "successful publication must retain decoded report");
        return;
    };
    assert_reports_match(published, &publication_roundtrip);
    assert!(publication.republish("{").is_err());
    assert!(publication.published_json().is_none() && publication.published().is_none());
    if report.is_green() {
        assert!(!report.sections().is_empty());
        assert!(report.sections().iter().all(|section| {
            section.get("coverage_complete").and_then(Value::as_bool) == Some(true)
                && section.get("is_green").and_then(Value::as_bool) == Some(true)
        }));
    }
}

fn seed() {
    exercise(encoded_fixture(false).as_bytes());
    exercise(encoded_fixture(true).as_bytes());
    ownership::seed();
    exercise(
        br#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"decimal":0.123456789012345678901234567890123456789,"large":18446744073709551617,"exponent":2.5000e-06}}"#,
    );
}

fuzz_target!(init: { seed(); }, |input: &[u8]| {
    exercise(input);
    ownership::exercise_owner_input(input);
});
