#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::parquet::{
    CURRENT_PARQUET_SCHEMA, ColumnType, MAX_PARQUET_BATCH_ROWS, ParquetPrivateRowsBatch,
    ParquetResourceMetadata, ParquetRowsAudience, ParquetRowsError, ParquetSchemaVersion,
    ResourceIdentityMetadata, ResourceLifecycleMetadata, Schema, SchemaError, SchemaFamily,
    project_private_rows, project_rows_for_audience,
    project_rows_for_audience_with_resource_metadata,
};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ResourceKey, ScopeKey, ScopeOutcome, ServiceId,
};
use parquet::data_type::{ByteArray, ByteArrayType, FixedLenByteArray, Int32Type};
use parquet::errors::ParquetError;
use parquet::file::properties::WriterProperties;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::writer::{SerializedFileWriter, SerializedRowGroupWriter};
use parquet::record::{Row, RowAccessor};
use parquet::schema::parser::parse_message_type;
use std::error::Error;
use std::fs::File;
use std::io::{Seek, Write};
use std::sync::Arc;

fn scope_key(resource: Option<&ResourceKey>, operation: &str) -> Result<ScopeKey, Box<dyn Error>> {
    let account = match resource {
        Some(key) => key.account.clone(),
        None => AccountId::parse("123456789012")?,
    };
    let region = match resource {
        Some(key) => key.region.clone(),
        None => Region::parse("us-east-1")?,
    };
    Ok(ScopeKey::new(
        account,
        region,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        resource.cloned(),
    )?)
}

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::{cost_finding as finding, ec2_resource as resource_key};

#[path = "air14/boundaries.rs"]
mod boundaries;
#[path = "air14/section_attribution.rs"]
mod section_attribution;

fn populated_view<'a>(
    keys: &'a [ResourceKey; 3],
    findings: &'a [Finding; 2],
    source: &'a [u8],
) -> Result<inventory_assessment::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    let [first_key, second_key, unknown_key] = keys;
    let [first_finding, second_finding] = findings;
    let coverage = [
        ResourceCoverageEvidence::new(first_key, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(second_key, Eligibility::Eligible, true, source),
    ];
    let unknown_coverage = [ResourceCoverageEvidence::new(
        unknown_key,
        Eligibility::Unknown,
        false,
        source,
    )];
    let links = [(first_key, source), (second_key, source)];
    let unknown_links = [(unknown_key, source)];
    let finding_refs = [first_finding, second_finding];
    let no_findings: [&Finding; 0] = [];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "known",
        status: SectionStatus::Complete,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    builder.add_section(SectionInput {
        id: "unknown",
        status: SectionStatus::Unknown,
        findings: &no_findings,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &unknown_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &unknown_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_001,
    })?;
    Ok(builder.finish())
}

fn resource_metadata(keys: &[ResourceKey; 3]) -> [ParquetResourceMetadata<'_>; 3] {
    let [first_key, second_key, unknown_key] = keys;
    [
        ParquetResourceMetadata::new(
            first_key,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-0abc1234"),
            ),
            ResourceLifecycleMetadata::new(
                Some("team-a"),
                Some("owned"),
                Some("active"),
                Some(1_735_689_600_100),
            ),
        ),
        ParquetResourceMetadata::new(
            second_key,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-0def5678"),
            ),
            ResourceLifecycleMetadata::new(
                Some("team-b"),
                Some("owned"),
                Some("retired"),
                Some(1_735_689_600_200),
            ),
        ),
        ParquetResourceMetadata::new(
            unknown_key,
            ResourceIdentityMetadata::new(None, None, None, None),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
    ]
}

fn assert_stable_schemas(batch: &ParquetPrivateRowsBatch<'_>) {
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        assert_eq!(batch.schema(family), CURRENT_PARQUET_SCHEMA.schema(family));
    }
}

fn assert_parquet_resource_roundtrip(
    rows: &[Row],
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.len(), batch.resource_rows().len());
    for (actual, expected) in rows.iter().zip(batch.resource_rows()) {
        assert_eq!(actual.get_string(0)?, expected.account_id());
        assert_eq!(actual.get_string(1)?, expected.region());
        assert_eq!(actual.get_string(2)?, expected.kind());
        assert_eq!(actual.get_string(3)?, expected.id());
        assert_eq!(actual.is_null(4)?, expected.owner().is_none());
        if let Some(owner) = expected.owner() {
            assert_eq!(actual.get_string(4)?, owner);
        }
        assert_eq!(actual.is_null(5)?, expected.ownership_status().is_none());
        if let Some(status) = expected.ownership_status() {
            assert_eq!(actual.get_string(5)?, status);
        }
        assert_eq!(actual.is_null(6)?, expected.lifecycle_status().is_none());
        if let Some(status) = expected.lifecycle_status() {
            assert_eq!(actual.get_string(6)?, status);
        }
        assert_eq!(
            actual.is_null(7)?,
            expected.lifecycle_observed_at_ms().is_none()
        );
        if let Some(value) = expected.lifecycle_observed_at_ms() {
            assert_eq!(actual.get_ulong(7)?, value);
        }
        assert_eq!(actual.is_null(8)?, expected.eligibility().is_none());
        if let Some(value) = expected.eligibility() {
            assert_eq!(actual.get_string(8)?, eligibility_name(value));
        }
        assert_eq!(actual.get_bool(9)?, expected.observed());
        assert_eq!(actual.get_string(10)?, expected.section_id());
    }
    Ok(())
}

fn assert_parquet_finding_rows(
    rows: &[Row],
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.len(), batch.finding_rows().len());
    for (actual, expected) in rows.iter().zip(batch.finding_rows()) {
        assert_eq!(
            actual.len(),
            batch.schema(SchemaFamily::Finding).columns().len()
        );
        assert_eq!(actual.get_string(0)?, expected.resource_account_id());
        assert_eq!(actual.get_string(1)?, expected.resource_region());
        assert_eq!(actual.get_string(2)?, expected.resource_kind());
        assert_eq!(actual.get_string(3)?, expected.resource_id());
        assert_eq!(actual.get_bytes(4)?.data(), expected.rule_id());
        assert_eq!(actual.get_bytes(5)?.data(), expected.rule_version());
        assert_eq!(actual.get_bytes(6)?.data(), expected.subject_key());
        assert_eq!(actual.get_bytes(7)?.data(), expected.stable_id());
        assert_eq!(actual.get_ulong(8)?, expected.period());
        assert_eq!(
            actual.get_string(9)?,
            coverage_name(expected.coverage_class())
        );
        assert_eq!(actual.get_string(10)?, reason_name(expected.reason_code()));
        assert_eq!(actual.get_ushort(11)?, expected.confidence_permille());
        assert_eq!(
            actual.get_string(12)?,
            amount_basis_name(expected.amount_basis())
        );
        assert_eq!(actual.is_null(13)?, expected.amount_micros().is_none());
        if let Some(value) = expected.amount_micros() {
            assert_eq!(actual.get_ulong(13)?, value);
        }
        assert_eq!(actual.is_null(14)?, expected.eligibility().is_none());
        if let Some(value) = expected.eligibility() {
            assert_eq!(actual.get_string(14)?, eligibility_name(value));
        }
        assert_eq!(actual.is_null(15)?, expected.scope_id().is_none());
        if let Some(scope) = expected.scope_id() {
            assert_eq!(actual.get_bytes(15)?.data(), scope.as_bytes());
        }
        assert_eq!(actual.get_bytes(16)?.data(), expected.evidence_source());
        assert_eq!(actual.get_ulong(17)?, expected.observed_at_ms());
        assert_eq!(
            actual.get_string(18)?,
            next_action_name(expected.next_action())
        );
        if batch.schema_version() == ParquetSchemaVersion::V2 {
            assert_eq!(actual.get_string(19)?, expected.section_id());
        }
    }
    Ok(())
}

fn assert_parquet_summary_rows(rows: &[Row]) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.len(), 2);
    let unknown = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "unknown"))
        .ok_or("missing serialized unknown summary")?;
    for column in 1..7 {
        assert!(
            unknown.is_null(column)?,
            "unknown summary column {column} must stay null"
        );
    }
    let known = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "known"))
        .ok_or("missing serialized known summary")?;
    assert_eq!(known.get_uint(1)?, 2);
    assert_eq!(known.get_uint(2)?, 2);
    assert_eq!(known.get_uint(3)?, 0);
    assert_eq!(known.get_uint(4)?, 0);
    assert_eq!(known.get_uint(5)?, 0);
    assert_eq!(known.get_uint(6)?, 0);
    Ok(())
}
fn assert_parquet_coverage_rows(rows: &[Row]) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.len(), 2);
    let unknown = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "unknown"))
        .ok_or("missing serialized unknown coverage")?;
    for column in [1, 2, 3, 4, 6, 12, 13] {
        assert!(
            unknown.is_null(column)?,
            "unknown coverage column {column} must stay null"
        );
    }
    assert_eq!(unknown.get_uint(5)?, 1);
    assert_eq!(unknown.get_uint(7)?, 0);
    assert_eq!(unknown.get_uint(8)?, 0);
    assert_eq!(unknown.get_uint(9)?, 0);
    assert_eq!(unknown.get_uint(10)?, 0);
    assert_eq!(unknown.get_ulong(11)?, 1_735_689_600_001);

    let known = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "known"))
        .ok_or("missing serialized known coverage")?;
    assert_eq!(known.get_uint(1)?, 2);
    assert_eq!(known.get_uint(2)?, 2);
    assert_eq!(known.get_uint(3)?, 0);
    assert_eq!(known.get_uint(4)?, 0);
    assert_eq!(known.get_uint(5)?, 0);
    assert_eq!(known.get_uint(6)?, 0);
    assert_eq!(known.get_uint(7)?, 0);
    assert_eq!(known.get_uint(8)?, 0);
    assert_eq!(known.get_uint(9)?, 0);
    assert_eq!(known.get_uint(10)?, 0);
    assert_eq!(known.get_ulong(11)?, 1_735_689_600_000);
    assert!(known.get_bool(12)?);
    assert_eq!(known.get_string(13)?, "complete");
    Ok(())
}

fn assert_partial_and_unavailable_coverage_rows(rows: &[Row]) -> Result<(), Box<dyn Error>> {
    assert_eq!(rows.len(), 2);
    let partial = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "partial"))
        .ok_or("missing serialized partial coverage")?;
    assert_eq!(partial.is_null(1)?, false);
    assert_eq!(partial.get_uint(8)?, 1);
    assert_eq!(partial.get_uint(9)?, 0);
    assert_eq!(partial.get_uint(10)?, 0);
    assert_eq!(partial.get_string(13)?, "partial");
    let unavailable = rows
        .iter()
        .find(|row| row.get_string(0).is_ok_and(|value| value == "unavailable"))
        .ok_or("missing serialized unavailable coverage")?;
    assert!(unavailable.is_null(1)?);
    assert!(unavailable.is_null(2)?);
    assert_eq!(unavailable.get_uint(9)?, 1);
    assert_eq!(unavailable.get_string(13)?, "unavailable");
    Ok(())
}

fn assert_resource_rows(
    batch: &ParquetPrivateRowsBatch<'_>,
    first_key: &ResourceKey,
    unknown_key: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(batch.resource_rows().len(), 3);
    let first = batch
        .resource_rows()
        .iter()
        .find(|row| row.resource() == first_key)
        .ok_or("missing first resource")?;
    assert_eq!(
        (
            first.section_id(),
            first.account_id(),
            first.region(),
            first.kind(),
            first.id()
        ),
        (
            "known",
            "123456789012",
            "us-east-1",
            "AWS::EC2::Instance",
            "i-0abc1234"
        )
    );
    assert_eq!(
        (
            first.owner(),
            first.ownership_status(),
            first.lifecycle_status(),
            first.lifecycle_observed_at_ms()
        ),
        (
            Some("team-a"),
            Some("owned"),
            Some("active"),
            Some(1_735_689_600_100)
        )
    );
    let unknown = batch
        .resource_rows()
        .iter()
        .find(|row| row.resource() == unknown_key)
        .ok_or("missing unknown resource")?;
    assert_eq!(
        (
            unknown.eligibility(),
            unknown.observed(),
            unknown.owner(),
            unknown.lifecycle_status()
        ),
        (None, false, None, None)
    );
    Ok(())
}

fn assert_coverage_rows(batch: &ParquetPrivateRowsBatch<'_>) -> Result<(), Box<dyn Error>> {
    assert_eq!(batch.coverage_rows().len(), 2);
    let unknown = batch
        .coverage_rows()
        .iter()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown coverage")?;
    assert_eq!(
        (
            unknown.eligible_resources(),
            unknown.observed_resources(),
            unknown.expected_scopes(),
            unknown.complete(),
            unknown.status()
        ),
        (None, None, None, None, None)
    );
    assert_eq!(unknown.unknown_resources(), 1);
    assert_eq!(
        (
            unknown.complete_scopes(),
            unknown.partial_scopes(),
            unknown.unavailable_scopes(),
            unknown.unknown_scopes()
        ),
        (0, 0, 0, 0)
    );
    Ok(())
}

fn assert_finding_rows(
    batch: &ParquetPrivateRowsBatch<'_>,
    first_key: &ResourceKey,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(batch.finding_rows().len(), 2);
    let first = batch.finding_rows().first().ok_or("missing finding")?;
    assert_eq!(first.section_id(), "known");
    assert_eq!(first.resource(), first_key);
    assert_eq!(first.amount_micros(), Some(125_000_000));
    assert_eq!(first.rule_id(), b"aws.ec2.cost");
    assert_eq!(first.rule_version(), b"2");
    assert_eq!(first.subject_key(), b"i-0abc1234");
    assert_eq!(first.period(), 17);
    assert_eq!(first.coverage_class(), CoverageClass::Fresh);
    assert_eq!(first.reason_code(), ReasonCode::None);
    assert_eq!(first.confidence_permille(), 1000);
    assert_eq!(
        first.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 125_000_000
        }
    );
    assert_eq!(first.eligibility(), Some(Eligibility::Eligible));
    let scope = first.scope_id().ok_or("missing finding scope")?;
    assert_eq!(scope.as_bytes(), b"aws/account-a");
    assert_eq!(first.evidence_source(), b"cur://aws/account-a/2026-12");
    assert_eq!(first.observed_at_ms(), 1_735_689_600_000);
    assert_eq!(first.next_action(), NextAction::Assess);
    Ok(())
}

fn assert_summary_rows(batch: &ParquetPrivateRowsBatch<'_>) -> Result<(), Box<dyn Error>> {
    assert_eq!(batch.finding_summaries().len(), 2);
    let unknown = batch
        .finding_summaries()
        .iter()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown summary")?;
    assert_eq!(
        (
            unknown.count(),
            unknown.fresh_count(),
            unknown.partial_count(),
            unknown.stale_count(),
            unknown.no_coverage_count(),
            unknown.unreadable_count(),
        ),
        (None, None, None, None, None, None),
    );
    Ok(())
}

fn parquet_message(schema: Schema<'_>, family: &str) -> String {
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
            let field = format!("{repetition} {physical} {}{logical};", column.name());
            field
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("message {family} {{ {fields} }}")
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

fn write_optional_u32<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[Option<u32>],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .filter_map(|value| value.map(|number| i32::from_ne_bytes(number.to_ne_bytes())))
        .collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<Int32Type>()
        .write_batch(&encoded, Some(&definitions), None)?;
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
fn write_required_u32<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[u32],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|number| i32::from_ne_bytes(number.to_ne_bytes()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<Int32Type>()
        .write_batch(&encoded, None, None)?;
    column.close()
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

fn write_optional_u64<W: Write + Send>(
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
        .filter_map(|value| value.as_deref().map(ByteArray::from))
        .collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing binary column".into()))?;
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
        .ok_or_else(|| ParquetError::General("missing binary column".into()))?;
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
        .map(|value| FixedLenByteArray::from(ByteArray::from(value.as_slice())))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing fixed binary column".into()))?;
    column
        .typed::<parquet::data_type::FixedLenByteArrayType>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_required_bool<W: Write + Send>(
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

fn write_required_u64<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[u64],
) -> Result<(), ParquetError> {
    let encoded = values
        .iter()
        .map(|number| i64::from_ne_bytes(number.to_ne_bytes()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing integer column".into()))?;
    column
        .typed::<parquet::data_type::Int64Type>()
        .write_batch(&encoded, None, None)?;
    column.close()
}

fn write_optional_bools<W: Write + Send>(
    group: &mut SerializedRowGroupWriter<'_, W>,
    values: &[Option<bool>],
) -> Result<(), ParquetError> {
    let encoded = values.iter().filter_map(|value| *value).collect::<Vec<_>>();
    let definitions = values
        .iter()
        .map(|value| i16::from(value.is_some()))
        .collect::<Vec<_>>();
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("missing boolean column".into()))?;
    column.typed::<parquet::data_type::BoolType>().write_batch(
        &encoded,
        Some(&definitions),
        None,
    )?;
    column.close()
}

fn write_finding_columns(
    group: &mut SerializedRowGroupWriter<'_, File>,
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), ParquetError> {
    let rows = batch.finding_rows();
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
        &rows
            .iter()
            .map(|row| coverage_name(row.coverage_class()))
            .collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &rows
            .iter()
            .map(|row| reason_name(row.reason_code()))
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
        &rows
            .iter()
            .map(|row| amount_basis_name(row.amount_basis()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_u64(
        group,
        &rows
            .iter()
            .map(|row| row.amount_micros())
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| row.eligibility().map(eligibility_name))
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
        &rows
            .iter()
            .map(|row| next_action_name(row.next_action()))
            .collect::<Vec<_>>(),
    )?;
    if batch.schema_version() == ParquetSchemaVersion::V2 {
        write_required_strings(
            group,
            &rows.iter().map(|row| row.section_id()).collect::<Vec<_>>(),
        )?;
    }
    Ok(())
}

fn write_finding_summary_columns(
    group: &mut SerializedRowGroupWriter<'_, File>,
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), ParquetError> {
    let rows = batch.finding_summaries();
    write_required_strings(
        group,
        &rows.iter().map(|row| row.section_id()).collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows.iter().map(|row| row.count()).collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows.iter().map(|row| row.fresh_count()).collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.partial_count())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows.iter().map(|row| row.stale_count()).collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.no_coverage_count())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.unreadable_count())
            .collect::<Vec<_>>(),
    )
}

fn write_resource_columns(
    group: &mut SerializedRowGroupWriter<'_, File>,
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), ParquetError> {
    let rows = batch.resource_rows();
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.account_id()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| Some(row.region()))
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows.iter().map(|row| Some(row.kind())).collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows.iter().map(|row| Some(row.id())).collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows.iter().map(|row| row.owner()).collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| row.ownership_status())
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| row.lifecycle_status())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u64(
        group,
        &rows
            .iter()
            .map(|row| row.lifecycle_observed_at_ms())
            .collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows
            .iter()
            .map(|row| {
                row.eligibility().map(|value| match value {
                    inventory_assessment::evidence::fact::Eligibility::Eligible => "eligible",
                    inventory_assessment::evidence::fact::Eligibility::DefaultResource => "default",
                    inventory_assessment::evidence::fact::Eligibility::Unknown => "unknown",
                })
            })
            .collect::<Vec<_>>(),
    )?;
    write_required_bool(
        group,
        &rows.iter().map(|row| row.observed()).collect::<Vec<_>>(),
    )?;
    write_required_strings(
        group,
        &rows.iter().map(|row| row.section_id()).collect::<Vec<_>>(),
    )
}

fn write_coverage_columns(
    group: &mut SerializedRowGroupWriter<'_, File>,
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<(), ParquetError> {
    let rows = batch.coverage_rows();
    write_required_strings(
        group,
        &rows.iter().map(|row| row.section_id()).collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.eligible_resources())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.observed_resources())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.default_resources())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.observed_default_resources())
            .collect::<Vec<_>>(),
    )?;
    write_required_u32(
        group,
        &rows
            .iter()
            .map(|row| row.unknown_resources())
            .collect::<Vec<_>>(),
    )?;
    write_optional_u32(
        group,
        &rows
            .iter()
            .map(|row| row.expected_scopes())
            .collect::<Vec<_>>(),
    )?;
    write_required_u32(
        group,
        &rows
            .iter()
            .map(|row| row.complete_scopes())
            .collect::<Vec<_>>(),
    )?;
    write_required_u32(
        group,
        &rows
            .iter()
            .map(|row| row.partial_scopes())
            .collect::<Vec<_>>(),
    )?;
    write_required_u32(
        group,
        &rows
            .iter()
            .map(|row| row.unavailable_scopes())
            .collect::<Vec<_>>(),
    )?;
    write_required_u32(
        group,
        &rows
            .iter()
            .map(|row| row.unknown_scopes())
            .collect::<Vec<_>>(),
    )?;
    write_required_u64(
        group,
        &rows
            .iter()
            .map(|row| row.observed_at_ms())
            .collect::<Vec<_>>(),
    )?;
    write_optional_bools(
        group,
        &rows.iter().map(|row| row.complete()).collect::<Vec<_>>(),
    )?;
    write_optional_strings(
        group,
        &rows.iter().map(|row| row.status()).collect::<Vec<_>>(),
    )
}

fn coverage_name(value: CoverageClass) -> &'static str {
    match value {
        CoverageClass::Fresh => "fresh",
        CoverageClass::Stale => "stale",
        CoverageClass::Partial => "partial",
        CoverageClass::NoCoverage => "no_coverage",
        CoverageClass::Unreadable => "unreadable",
    }
}

fn reason_name(value: ReasonCode) -> &'static str {
    match value {
        ReasonCode::FieldAbsent => "field_absent",
        ReasonCode::PartialCoverage => "partial_coverage",
        ReasonCode::StaleWindow => "stale_window",
        ReasonCode::SourceUnreadable => "source_unreadable",
        ReasonCode::RuleVersionMismatch => "rule_version_mismatch",
        ReasonCode::SuppressionExpired => "suppression_expired",
        ReasonCode::None => "none",
    }
}

fn eligibility_name(value: Eligibility) -> &'static str {
    match value {
        Eligibility::Eligible => "eligible",
        Eligibility::DefaultResource => "default",
        Eligibility::Unknown => "unknown",
    }
}

fn amount_basis_name(value: AmountBasis) -> &'static str {
    match value {
        AmountBasis::Absent => "absent",
        AmountBasis::KnownZero => "known_zero",
        AmountBasis::Gross { .. } => "gross",
        AmountBasis::Incremental { .. } => "incremental",
        AmountBasis::Uncertain { .. } => "uncertain",
    }
}

fn next_action_name(value: NextAction) -> &'static str {
    match value {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect_missing",
        NextAction::RestoreAccess => "restore_access",
        NextAction::ReviewRule => "review_rule",
        NextAction::ReviewSuppression => "review_suppression",
        NextAction::ReviewEligibility => "review_eligibility",
        NextAction::ResolveScope => "resolve_scope",
    }
}

fn parquet_resource_rows(batch: &ParquetPrivateRowsBatch<'_>) -> Result<Vec<Row>, Box<dyn Error>> {
    parquet_rows_from_file(
        batch.schema(SchemaFamily::Resource),
        "air14_resource",
        |group| write_resource_columns(group, batch),
    )
}

fn parquet_finding_rows(batch: &ParquetPrivateRowsBatch<'_>) -> Result<Vec<Row>, Box<dyn Error>> {
    parquet_rows_from_file(
        batch.schema(SchemaFamily::Finding),
        "air14_finding",
        |group| write_finding_columns(group, batch),
    )
}

fn parquet_finding_summary_rows(
    batch: &ParquetPrivateRowsBatch<'_>,
) -> Result<Vec<Row>, Box<dyn Error>> {
    parquet_rows_from_file(
        batch.schema(SchemaFamily::FindingSummary),
        "air14_finding_summary",
        |group| write_finding_summary_columns(group, batch),
    )
}

fn parquet_coverage_rows(batch: &ParquetPrivateRowsBatch<'_>) -> Result<Vec<Row>, Box<dyn Error>> {
    parquet_rows_from_file(
        batch.schema(SchemaFamily::Coverage),
        "air14_coverage",
        |group| write_coverage_columns(group, batch),
    )
}

fn parquet_rows_from_file(
    schema: Schema<'_>,
    family: &str,
    write_rows: impl FnOnce(&mut SerializedRowGroupWriter<'_, File>) -> Result<(), ParquetError>,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let message = parquet_message(schema, family);
    let parsed_schema = Arc::new(parse_message_type(&message)?);
    let properties = Arc::new(WriterProperties::builder().build());
    let mut writer = SerializedFileWriter::new(tempfile::tempfile()?, parsed_schema, properties)?;
    {
        let mut group = writer.next_row_group()?;
        write_rows(&mut group)?;
        group.close()?;
    }
    let mut file = writer.into_inner()?;
    file.rewind()?;
    let reader = SerializedFileReader::new(file)?;
    Ok(reader.get_row_iter(None)?.collect::<Result<Vec<_>, _>>()?)
}

#[test]
fn consumer_batch_preserves_identity_coverage_unknowns_and_schema() -> Result<(), Box<dyn Error>> {
    let keys = [
        resource_key("i-0abc1234")?,
        resource_key("i-0def5678")?,
        resource_key("i-unknown")?,
    ];
    let [first_key, _, unknown_key] = &keys;
    let source = b"cur://aws/account-a/2026-12";
    let findings = [
        finding(source, b"i-0abc1234")?,
        finding(source, b"i-0def5678")?,
    ];
    let view = populated_view(&keys, &findings, source)?;
    let metadata = resource_metadata(&keys);
    let batch = project_rows_for_audience_with_resource_metadata(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
    )?;
    assert!(matches!(
        project_rows_for_audience(&view, ParquetRowsAudience::ShareSafe),
        Err(ParquetRowsError::ShareProjectionUnavailable)
    ));
    assert!(matches!(
        project_rows_for_audience_with_resource_metadata(
            &view,
            &metadata,
            ParquetRowsAudience::ShareSafe,
        ),
        Err(ParquetRowsError::ShareProjectionUnavailable)
    ));
    assert_eq!(batch.resource_rows().len(), 3);

    assert_stable_schemas(&batch);
    assert_resource_rows(&batch, first_key, unknown_key)?;
    assert_coverage_rows(&batch)?;
    assert_finding_rows(&batch, first_key)?;
    assert_summary_rows(&batch)?;
    assert_parquet_resource_roundtrip(&parquet_resource_rows(&batch)?, &batch)?;
    assert_parquet_finding_rows(&parquet_finding_rows(&batch)?, &batch)?;
    assert_parquet_summary_rows(&parquet_finding_summary_rows(&batch)?)?;
    assert_parquet_coverage_rows(&parquet_coverage_rows(&batch)?)?;
    Ok(())
}

#[test]
fn rejected_conversion_after_success_returns_no_batch_and_recovers() -> Result<(), Box<dyn Error>> {
    let keys = [
        resource_key("i-0abc1234")?,
        resource_key("i-0def5678")?,
        resource_key("i-unknown")?,
    ];
    let [_, second_key, _] = &keys;
    let source = b"cur://aws/account-a/2026-12";
    let findings = [
        finding(source, b"i-0abc1234")?,
        finding(source, b"i-0def5678")?,
    ];
    let view = populated_view(&keys, &findings, source)?;
    let metadata = resource_metadata(&keys);
    let accepted = project_rows_for_audience_with_resource_metadata(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(accepted.resource_rows().len(), 3);

    let [first_metadata, _, third_metadata] = resource_metadata(&keys);
    let invalid = [
        first_metadata,
        ParquetResourceMetadata::new(
            second_key,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-mismatch"),
            ),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
        third_metadata,
    ];
    assert!(matches!(
        project_rows_for_audience_with_resource_metadata(
            &view,
            &invalid,
            ParquetRowsAudience::Private,
        ),
        Err(ParquetRowsError::Schema(
            SchemaError::ResourceMetadataMismatch
        ))
    ));
    assert_eq!(accepted.resource_rows().len(), 3);

    let recovered = project_rows_for_audience_with_resource_metadata(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(recovered.resource_rows().len(), 3);
    assert_eq!(recovered.finding_rows().len(), 2);
    assert_eq!(
        recovered.resource_rows().get(1).map(|row| row.id()),
        Some("i-0def5678"),
    );
    assert_parquet_finding_rows(&parquet_finding_rows(&recovered)?, &recovered)?;
    Ok(())
}

fn assert_empty_batch(batch: &ParquetPrivateRowsBatch<'_>) {
    assert_stable_schemas(batch);
    assert!(batch.resource_rows().is_empty());
    assert!(batch.finding_rows().is_empty());
    assert!(batch.finding_summaries().is_empty());
    assert!(batch.coverage_rows().is_empty());
}

#[test]
fn empty_consumer_batch_has_zero_rows_and_stable_schema() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let batch = project_private_rows(&view)?;
    assert_empty_batch(&batch);
    assert!(parquet_resource_rows(&batch)?.is_empty());
    assert!(parquet_finding_rows(&batch)?.is_empty());
    assert!(parquet_finding_summary_rows(&batch)?.is_empty());
    assert!(parquet_coverage_rows(&batch)?.is_empty());
    Ok(())
}
