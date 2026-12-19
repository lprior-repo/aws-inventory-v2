use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::parquet::{
    CURRENT_PARQUET_SCHEMA, Column, ColumnType, MAX_PARQUET_BATCH_ROWS, MAX_SCHEMA_COLUMNS,
    ParquetResourceMetadata, ParquetSchemaVersion, ResourceIdentityMetadata,
    ResourceLifecycleMetadata, Schema, SchemaError, SchemaFamily, prepare_report,
    prepare_report_with_resource_metadata, project_view, project_view_with_resource_metadata,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::error::Error;

fn add_resource_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'static str,
    resources: &'a [ResourceKey],
) -> Result<(), Box<dyn Error>> {
    const SOURCE: &[u8] = b"cur://aws/account-a/2026-12";
    let count = u32::try_from(resources.len())?;
    let coverage = resources
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let links = resources
        .iter()
        .map(|key| (key, SOURCE))
        .collect::<Vec<_>>();
    let no_findings: [&Finding; 0] = [];
    builder.add_section(SectionInput {
        id,
        status: SectionStatus::Complete,
        findings: &no_findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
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
        observed_at_ms: 1,
    })?;
    Ok(())
}

fn resource_keys(count: usize) -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    (0..count)
        .map(|index| resource_key(&format!("i-{index}")))
        .collect()
}

fn bounded_resource_view(resources: &[ResourceKey]) -> Result<AssessmentView<'_>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    let mut chunks = resources.chunks(MAX_PARQUET_BATCH_ROWS);
    if let Some(chunk) = chunks.next() {
        add_resource_section(&mut builder, "bounded", chunk)?;
    }
    if let Some(chunk) = chunks.next() {
        add_resource_section(&mut builder, "bounded-overflow", chunk)?;
    }
    Ok(builder.finish())
}

fn resource_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    )?;
    Ok(Finding::new(
        b"aws.ec2.cost",
        b"2",
        subject,
        source,
        EvidenceReference::from_bytes([7; 32]),
        17,
        envelope,
    )?)
}

fn populated_view<'a>(
    keys: &'a [ResourceKey; 3],
    findings: &'a [Finding],
    source: &'a [u8],
) -> Result<inventory_assessment::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    let [first_key, second_key, unknown_key] = keys;
    let [first_finding, second_finding] = findings else {
        return Err(std::io::Error::other("expected two findings").into());
    };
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
    let empty_findings: [&Finding; 0] = [];
    builder.add_section(SectionInput {
        id: "unknown",
        status: SectionStatus::Unknown,
        findings: &empty_findings,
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

fn resource_schema_signature() -> [Column; 11] {
    [
        Column::new("resource.account_id", ColumnType::Utf8, true, true),
        Column::new("resource.region", ColumnType::Utf8, true, true),
        Column::new("resource.kind", ColumnType::Utf8, true, true),
        Column::new("resource.id", ColumnType::Utf8, true, true),
        Column::new("ownership.owner", ColumnType::Utf8, true, true),
        Column::new("ownership.status", ColumnType::Utf8, true, true),
        Column::new("lifecycle.status", ColumnType::Utf8, true, true),
        Column::new("lifecycle.observed_at_ms", ColumnType::UInt64, true, true),
        Column::new("resource.eligibility", ColumnType::Utf8, true, true),
        Column::new("resource.observed", ColumnType::Boolean, false, false),
        Column::new("resource.section_id", ColumnType::Utf8, false, false),
    ]
}

fn finding_schema_signature() -> [Column; 19] {
    [
        Column::new("finding.resource_account_id", ColumnType::Utf8, true, true),
        Column::new("finding.resource_region", ColumnType::Utf8, true, true),
        Column::new("finding.resource_kind", ColumnType::Utf8, true, true),
        Column::new("finding.resource_id", ColumnType::Utf8, true, true),
        Column::new("finding.rule_id", ColumnType::Binary, false, false),
        Column::new("finding.rule_version", ColumnType::Binary, false, false),
        Column::new("finding.subject_key", ColumnType::Binary, false, false),
        Column::new(
            "finding.stable_id",
            ColumnType::FixedSizeBinary32,
            false,
            false,
        ),
        Column::new("finding.period", ColumnType::UInt64, false, false),
        Column::new("finding.coverage_class", ColumnType::Utf8, false, false),
        Column::new("finding.reason_code", ColumnType::Utf8, false, false),
        Column::new(
            "finding.confidence_permille",
            ColumnType::UInt16,
            false,
            false,
        ),
        Column::new("finding.amount_basis", ColumnType::Utf8, false, false),
        Column::new("finding.amount_micros", ColumnType::UInt64, true, true),
        Column::new("finding.eligibility", ColumnType::Utf8, true, true),
        Column::new("finding.scope_id", ColumnType::Binary, true, true),
        Column::new("finding.evidence_source", ColumnType::Binary, false, false),
        Column::new("finding.observed_at_ms", ColumnType::UInt64, false, false),
        Column::new("finding.next_action", ColumnType::Utf8, false, false),
    ]
}

fn summary_schema_signature() -> [Column; 7] {
    [
        Column::new("findings.section_id", ColumnType::Utf8, false, false),
        Column::new("findings.count", ColumnType::UInt32, true, true),
        Column::new("findings.fresh_count", ColumnType::UInt32, true, true),
        Column::new("findings.partial_count", ColumnType::UInt32, true, true),
        Column::new("findings.stale_count", ColumnType::UInt32, true, true),
        Column::new("findings.no_coverage_count", ColumnType::UInt32, true, true),
        Column::new("findings.unreadable_count", ColumnType::UInt32, true, true),
    ]
}

fn coverage_schema_signature() -> [Column; 14] {
    [
        Column::new("coverage.section_id", ColumnType::Utf8, false, false),
        Column::new(
            "coverage.eligible_resources",
            ColumnType::UInt32,
            true,
            true,
        ),
        Column::new(
            "coverage.observed_resources",
            ColumnType::UInt32,
            true,
            true,
        ),
        Column::new("coverage.default_resources", ColumnType::UInt32, true, true),
        Column::new(
            "coverage.observed_default_resources",
            ColumnType::UInt32,
            true,
            true,
        ),
        Column::new(
            "coverage.unknown_resources",
            ColumnType::UInt32,
            false,
            false,
        ),
        Column::new("coverage.expected_scopes", ColumnType::UInt32, true, true),
        Column::new("coverage.complete_scopes", ColumnType::UInt32, false, false),
        Column::new("coverage.partial_scopes", ColumnType::UInt32, false, false),
        Column::new(
            "coverage.unavailable_scopes",
            ColumnType::UInt32,
            false,
            false,
        ),
        Column::new("coverage.unknown_scopes", ColumnType::UInt32, false, false),
        Column::new("coverage.observed_at_ms", ColumnType::UInt64, false, false),
        Column::new("coverage.complete", ColumnType::Boolean, true, true),
        Column::new("coverage.status", ColumnType::Utf8, true, true),
    ]
}

fn assert_schema_signature(family: SchemaFamily, expected: &[Column]) {
    assert_eq!(CURRENT_PARQUET_SCHEMA.schema(family).columns(), expected);
}

fn stat<'a>(
    plan: &'a inventory_assessment::report::parquet::ParquetReportPlan,
    family: SchemaFamily,
    name: &str,
) -> Option<&'a inventory_assessment::report::parquet::ColumnStatistics> {
    plan.statistics(family)
        .columns()
        .iter()
        .find(|column| column.column() == name)
}

#[test]
fn stable_schema_has_typed_nullable_unknown_columns_and_empty_report_metadata() {
    assert_schema_signature(SchemaFamily::Resource, &resource_schema_signature());
    assert_schema_signature(SchemaFamily::Finding, &finding_schema_signature());
    assert_schema_signature(SchemaFamily::FindingSummary, &summary_schema_signature());
    assert_schema_signature(SchemaFamily::Coverage, &coverage_schema_signature());
    assert_eq!(CURRENT_PARQUET_SCHEMA.version(), ParquetSchemaVersion::V1);
    assert_eq!(CURRENT_PARQUET_SCHEMA.version().number(), 1);
    assert!(CURRENT_PARQUET_SCHEMA.validate().is_ok());
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        let schema = CURRENT_PARQUET_SCHEMA.schema(family);
        assert!(!schema.columns().is_empty());
        assert!(schema.columns().len() <= MAX_SCHEMA_COLUMNS);
        assert!(
            schema
                .columns()
                .iter()
                .all(|column| !column.is_unknown_capable() || column.is_nullable())
        );
    }
    let account_id = CURRENT_PARQUET_SCHEMA
        .schema(SchemaFamily::Resource)
        .columns()
        .first()
        .map(|column| (column.name(), column.data_type(), column.is_nullable()));
    assert_eq!(
        account_id,
        Some(("resource.account_id", ColumnType::Utf8, true))
    );
    let amount = CURRENT_PARQUET_SCHEMA
        .schema(SchemaFamily::Finding)
        .columns()
        .get(13)
        .map(|column| (column.name(), column.data_type(), column.is_nullable()));
    assert_eq!(
        amount,
        Some(("finding.amount_micros", ColumnType::UInt64, true))
    );
}

#[test]
fn nullable_constructor_rejects_invalid_unknown_then_accepts_recovery() -> Result<(), Box<dyn Error>>
{
    let keys = [
        resource_key("i-0abc1234")?,
        resource_key("i-0def5678")?,
        resource_key("i-unknown")?,
    ];
    let findings = [
        finding(b"cur://aws/account-a/2026-12", b"i-0abc1234")?,
        finding(b"cur://aws/account-a/2026-12", b"i-0def5678")?,
    ];
    let view = populated_view(&keys, &findings, b"cur://aws/account-a/2026-12")?;
    let valid = [Column::new("known", ColumnType::Utf8, false, false)];
    let valid_schema = Schema::try_new(&valid)?;
    assert_eq!(valid_schema.columns(), valid.as_slice());
    assert_eq!(
        prepare_report(&view)?.schema(SchemaFamily::Resource),
        CURRENT_PARQUET_SCHEMA.schema(SchemaFamily::Resource)
    );

    let invalid = [Column::new("unknown", ColumnType::UInt64, false, true)];
    assert_eq!(
        Schema::try_new(&invalid),
        Err(SchemaError::UnknownFieldMustBeNullable { field: "unknown" })
    );
    assert_eq!(
        prepare_report(&view)?.schema(SchemaFamily::Resource),
        CURRENT_PARQUET_SCHEMA.schema(SchemaFamily::Resource)
    );

    let recovered = [Column::new("unknown", ColumnType::UInt64, true, true)];
    let recovered_schema = Schema::try_new(&recovered)?;
    assert_eq!(recovered_schema.columns(), recovered.as_slice());
    let empty = ViewBuilder::new().finish();
    let empty_plan = prepare_report(&empty)?;
    assert_eq!(
        empty_plan.schema(SchemaFamily::Resource),
        CURRENT_PARQUET_SCHEMA.schema(SchemaFamily::Resource)
    );
    assert_eq!(empty_plan.statistics(SchemaFamily::Resource).row_count(), 0);
    Ok(())
}

fn valid_metadata(keys: &[ResourceKey; 3]) -> [ParquetResourceMetadata<'_>; 3] {
    [
        ParquetResourceMetadata::new(
            &keys[0],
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
            &keys[1],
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
            &keys[2],
            ResourceIdentityMetadata::new(None, None, None, None),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
    ]
}

fn assert_plan_statistics(plan: &inventory_assessment::report::parquet::ParquetReportPlan) {
    assert_eq!(plan.schema_version(), ParquetSchemaVersion::V1);
    assert_eq!(plan.statistics(SchemaFamily::Resource).row_count(), 3);
    assert_eq!(plan.statistics(SchemaFamily::Finding).row_count(), 2);
    assert_eq!(plan.statistics(SchemaFamily::FindingSummary).row_count(), 2);
    assert_eq!(plan.statistics(SchemaFamily::Coverage).row_count(), 2);
    assert_eq!(
        stat(plan, SchemaFamily::Resource, "resource.account_id")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((3, 0))
    );
    assert_eq!(
        stat(plan, SchemaFamily::Resource, "ownership.owner")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((0, 3))
    );
    assert_eq!(
        stat(plan, SchemaFamily::Finding, "finding.amount_micros")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((2, 0))
    );
    assert_eq!(
        stat(plan, SchemaFamily::FindingSummary, "findings.count")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((1, 1))
    );
    for name in [
        "findings.fresh_count",
        "findings.partial_count",
        "findings.stale_count",
        "findings.no_coverage_count",
        "findings.unreadable_count",
    ] {
        assert_eq!(
            stat(plan, SchemaFamily::FindingSummary, name)
                .map(|row| (row.known_rows(), row.null_rows())),
            Some((1, 1))
        );
    }
    assert_eq!(
        stat(plan, SchemaFamily::Coverage, "coverage.eligible_resources")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((1, 1))
    );
}

fn assert_projected_resource_metadata(
    view: &inventory_assessment::evidence::view::AssessmentView<'_>,
    keys: &[ResourceKey; 3],
    metadata: &[ParquetResourceMetadata<'_>; 3],
) -> Result<(), Box<dyn Error>> {
    let batch = project_view_with_resource_metadata(view, metadata)?;
    assert_resource_rows(&batch, keys)?;
    assert_section_rows(&batch)?;
    assert_finding_rows(&batch, keys)?;
    Ok(())
}

fn assert_resource_rows(
    batch: &inventory_assessment::report::parquet::ParquetBatch<'_, '_>,
    keys: &[ResourceKey; 3],
) -> Result<(), Box<dyn Error>> {
    let rows = batch.resource_rows().collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    let first = rows
        .iter()
        .find(|row| row.resource() == &keys[0])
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
    let second = rows
        .iter()
        .find(|row| row.resource() == &keys[1])
        .ok_or("missing second resource")?;
    assert_eq!(
        (
            second.section_id(),
            second.account_id(),
            second.region(),
            second.kind(),
            second.id()
        ),
        (
            "known",
            "123456789012",
            "us-east-1",
            "AWS::EC2::Instance",
            "i-0def5678"
        )
    );
    assert_eq!(
        (
            second.owner(),
            second.ownership_status(),
            second.lifecycle_status(),
            second.lifecycle_observed_at_ms()
        ),
        (
            Some("team-b"),
            Some("owned"),
            Some("retired"),
            Some(1_735_689_600_200)
        )
    );
    let unknown = rows
        .iter()
        .find(|row| row.resource() == &keys[2])
        .ok_or("missing unknown resource")?;
    assert_eq!(
        (
            unknown.account_id(),
            unknown.region(),
            unknown.kind(),
            unknown.id()
        ),
        (
            "123456789012",
            "us-east-1",
            "AWS::EC2::Instance",
            "i-unknown"
        )
    );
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

fn assert_section_rows(
    batch: &inventory_assessment::report::parquet::ParquetBatch<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    let summaries = batch.finding_summaries().collect::<Vec<_>>();
    assert_eq!(summaries.len(), 2);
    let known_summary = summaries
        .iter()
        .find(|row| row.section_id() == "known")
        .ok_or("missing known summary")?;
    assert_eq!(
        (known_summary.count(), known_summary.fresh_count()),
        (Some(2), Some(2))
    );
    let unknown_summary = summaries
        .iter()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown summary")?;
    assert_eq!(
        (
            unknown_summary.count(),
            unknown_summary.fresh_count(),
            unknown_summary.partial_count(),
            unknown_summary.stale_count(),
            unknown_summary.no_coverage_count(),
            unknown_summary.unreadable_count(),
        ),
        (None, None, None, None, None, None),
    );
    let coverage = batch.coverage_rows().collect::<Vec<_>>();
    assert_eq!(coverage.len(), 2);
    let known_coverage = coverage
        .iter()
        .find(|row| row.section_id() == "known")
        .ok_or("missing known coverage")?;
    assert_eq!(
        (
            known_coverage.eligible_resources(),
            known_coverage.observed_resources()
        ),
        (Some(2), Some(2))
    );
    assert_eq!(
        (
            known_coverage.default_resources(),
            known_coverage.expected_scopes(),
            known_coverage.complete(),
            known_coverage.status()
        ),
        (Some(0), Some(0), Some(true), Some("complete"))
    );
    let unknown_coverage = coverage
        .iter()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown coverage")?;
    assert_eq!(
        (
            unknown_coverage.eligible_resources(),
            unknown_coverage.observed_resources(),
            unknown_coverage.expected_scopes(),
            unknown_coverage.complete(),
            unknown_coverage.status()
        ),
        (None, None, None, None, None)
    );
    assert_eq!(unknown_coverage.unknown_resources(), 1);
    Ok(())
}

#[test]
fn complete_empty_findings_summary_has_known_zeroes() -> Result<(), Box<dyn Error>> {
    let key = resource_key("i-empty")?;
    let source = b"cur://aws/account-a/2026-12";
    let no_findings: [&Finding; 0] = [];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "complete-empty",
        status: SectionStatus::Complete,
        findings: &no_findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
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
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    let plan = prepare_report(&view)?;
    for name in [
        "findings.count",
        "findings.fresh_count",
        "findings.partial_count",
        "findings.stale_count",
        "findings.no_coverage_count",
        "findings.unreadable_count",
    ] {
        assert_eq!(
            stat(&plan, SchemaFamily::FindingSummary, name)
                .map(|column| (column.known_rows(), column.null_rows())),
            Some((1, 0))
        );
    }
    let batch = project_view(&view)?;
    let summary = batch
        .finding_summaries()
        .next()
        .ok_or("missing complete empty summary")?;
    assert_eq!(
        (
            summary.count(),
            summary.fresh_count(),
            summary.partial_count(),
            summary.stale_count(),
            summary.no_coverage_count(),
            summary.unreadable_count(),
        ),
        (Some(0), Some(0), Some(0), Some(0), Some(0), Some(0)),
    );
    Ok(())
}

#[test]
fn partial_empty_findings_summary_is_nullable() -> Result<(), Box<dyn Error>> {
    let key = resource_key("i-0abc1234")?;
    let source = b"cur://aws/account-a/2026-12";
    let no_findings: [&Finding; 0] = [];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "partial-empty",
        status: SectionStatus::Partial,
        findings: &no_findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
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
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    let plan = prepare_report(&view)?;
    for name in [
        "findings.count",
        "findings.fresh_count",
        "findings.partial_count",
        "findings.stale_count",
        "findings.no_coverage_count",
        "findings.unreadable_count",
    ] {
        assert_eq!(
            stat(&plan, SchemaFamily::FindingSummary, name)
                .map(|column| (column.known_rows(), column.null_rows())),
            Some((0, 1))
        );
    }
    let summary = project_view(&view)?
        .finding_summaries()
        .next()
        .ok_or("missing partial-empty summary")?;
    assert_eq!(
        (
            summary.count(),
            summary.fresh_count(),
            summary.partial_count(),
            summary.stale_count(),
            summary.no_coverage_count(),
            summary.unreadable_count(),
        ),
        (None, None, None, None, None, None),
    );
    Ok(())
}

fn assert_finding_rows(
    batch: &inventory_assessment::report::parquet::ParquetBatch<'_, '_>,
    keys: &[ResourceKey; 3],
) -> Result<(), Box<dyn Error>> {
    let rows = batch.finding_rows().collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    for (row, key) in rows.iter().zip(keys.iter().take(2)) {
        assert_eq!(row.section_id(), "known");
        assert_eq!(row.resource(), key);
        assert_eq!(row.amount_micros(), Some(125_000_000));
        assert_eq!(row.rule_id(), b"aws.ec2.cost");
    }
    Ok(())
}

#[test]
fn production_preflight_projects_known_and_unknown_rows_and_recovers_after_rejection()
-> Result<(), Box<dyn Error>> {
    let keys = [
        resource_key("i-0abc1234")?,
        resource_key("i-0def5678")?,
        resource_key("i-unknown")?,
    ];
    let source = b"cur://aws/account-a/2026-12";
    let findings = [
        finding(source, b"i-0abc1234")?,
        finding(source, b"i-0def5678")?,
    ];
    let view = populated_view(&keys, &findings, source)?;
    let baseline = prepare_report(&view)?;
    assert_plan_statistics(&baseline);
    let wrong_resource = resource_key("i-other")?;
    let correct_metadata = valid_metadata(&keys);
    let wrong_rows = [
        correct_metadata[0],
        ParquetResourceMetadata::new(
            &wrong_resource,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-other"),
            ),
            ResourceLifecycleMetadata::new(
                Some("team-b"),
                Some("owned"),
                Some("retired"),
                Some(1_735_689_600_200),
            ),
        ),
        correct_metadata[2],
    ];
    assert_eq!(
        prepare_report_with_resource_metadata(&view, &wrong_rows),
        Err(SchemaError::ResourceMetadataMismatch)
    );
    let mut bad_identity = valid_metadata(&keys);
    bad_identity[0] = ParquetResourceMetadata::new(
        &keys[0],
        ResourceIdentityMetadata::new(
            Some("123456789012"),
            Some("us-east-1"),
            Some("AWS::EC2::Instance"),
            Some("i-wrong"),
        ),
        ResourceLifecycleMetadata::new(
            Some("team-a"),
            Some("owned"),
            Some("active"),
            Some(1_735_689_600_100),
        ),
    );
    assert_eq!(
        prepare_report_with_resource_metadata(&view, &bad_identity),
        Err(SchemaError::ResourceMetadataMismatch)
    );
    let mut missing_identity = valid_metadata(&keys);
    missing_identity[0] = ParquetResourceMetadata::new(
        &keys[0],
        ResourceIdentityMetadata::new(
            None,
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
    );
    let missing_identity_batch = project_view_with_resource_metadata(&view, &missing_identity)?;
    let resource_identity = missing_identity_batch
        .resource_rows()
        .next()
        .ok_or("missing resource row")?;
    let finding_identity = missing_identity_batch
        .finding_rows()
        .next()
        .ok_or("missing finding row")?;
    assert_eq!(resource_identity.account_id(), "123456789012");
    assert_eq!(resource_identity.region(), "us-east-1");
    assert_eq!(resource_identity.kind(), "AWS::EC2::Instance");
    assert_eq!(resource_identity.id(), "i-0abc1234");
    assert_eq!(finding_identity.resource_account_id(), "123456789012");
    assert_eq!(
        finding_identity.resource_region(),
        resource_identity.region()
    );
    assert_eq!(finding_identity.resource_kind(), resource_identity.kind());
    assert_eq!(finding_identity.resource_id(), resource_identity.id());
    assert_eq!(resource_identity.resource(), finding_identity.resource());
    assert_eq!(
        prepare_report_with_resource_metadata(&view, &bad_identity),
        Err(SchemaError::ResourceMetadataMismatch)
    );
    let missing_identity_plan = prepare_report_with_resource_metadata(&view, &missing_identity)?;
    assert_eq!(
        stat(
            &missing_identity_plan,
            SchemaFamily::Resource,
            "resource.account_id"
        )
        .map(|row| (row.known_rows(), row.null_rows())),
        Some((3, 0))
    );
    assert_plan_statistics(&baseline);
    let metadata = valid_metadata(&keys);
    assert_projected_resource_metadata(&view, &keys, &metadata)?;
    let recovered = prepare_report_with_resource_metadata(&view, &metadata)?;
    assert_eq!(
        stat(&recovered, SchemaFamily::Resource, "ownership.owner")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((2, 1))
    );
    assert_eq!(
        stat(&recovered, SchemaFamily::Resource, "lifecycle.status")
            .map(|row| (row.known_rows(), row.null_rows())),
        Some((2, 1))
    );
    assert_eq!(
        stat(
            &recovered,
            SchemaFamily::Resource,
            "lifecycle.observed_at_ms"
        )
        .map(|row| (row.known_rows(), row.null_rows())),
        Some((2, 1))
    );
    assert_eq!(
        stat(
            &recovered,
            SchemaFamily::Finding,
            "finding.resource_account_id"
        )
        .map(|row| (row.known_rows(), row.null_rows())),
        Some((2, 0))
    );
    Ok(())
}

#[test]
fn public_projection_accepts_exact_batch_limit_and_rejects_one_over() -> Result<(), Box<dyn Error>>
{
    let exact_keys = resource_keys(MAX_PARQUET_BATCH_ROWS)?;
    let exact_view = bounded_resource_view(&exact_keys)?;
    let exact_batch = project_view(&exact_view)?;
    assert_eq!(exact_batch.resource_rows().count(), MAX_PARQUET_BATCH_ROWS);

    let oversized_keys = resource_keys(MAX_PARQUET_BATCH_ROWS + 1)?;
    let oversized_view = bounded_resource_view(&oversized_keys)?;
    assert_eq!(
        project_view(&oversized_view).err(),
        Some(SchemaError::BatchTooLarge {
            family: SchemaFamily::Resource,
            count: MAX_PARQUET_BATCH_ROWS + 1,
            max: MAX_PARQUET_BATCH_ROWS,
        }),
    );
    Ok(())
}

#[test]
fn empty_view_keeps_declared_schemas_and_zero_row_statistics() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let batch = project_view(&view)?;
    let plan = prepare_report(&view)?;
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        assert_eq!(batch.schema(family), CURRENT_PARQUET_SCHEMA.schema(family));
        assert_eq!(plan.statistics(family).row_count(), 0);
        assert_eq!(plan.schema(family), CURRENT_PARQUET_SCHEMA.schema(family));
        assert!(
            plan.statistics(family)
                .columns()
                .iter()
                .all(|column| { column.known_rows() == 0 && column.null_rows() == 0 })
        );
    }
    assert!(batch.resource_rows().next().is_none());
    assert!(batch.finding_rows().next().is_none());
    assert!(batch.finding_summaries().next().is_none());
    assert!(batch.coverage_rows().next().is_none());
    Ok(())
}

proptest! {
    #[test]
    fn unknown_capable_columns_are_accepted_only_when_nullable(nullable: bool, unknown_capable: bool) {
        let columns = [Column::new("field", ColumnType::UInt32, nullable, unknown_capable)];
        let result = Schema::try_new(&columns);
        prop_assert_eq!(result.is_ok(), !unknown_capable || nullable);
    }

    #[test]
    fn schema_column_limit_is_bounded(count in 0usize..=MAX_SCHEMA_COLUMNS + 1) {
        let columns = vec![Column::new("known", ColumnType::Boolean, false, false); count];
        prop_assert_eq!(Schema::try_new(&columns).is_ok(), count <= MAX_SCHEMA_COLUMNS);
    }
}
