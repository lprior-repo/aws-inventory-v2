use super::schema::{
    CURRENT_PARQUET_SCHEMA, Column, ColumnType, MAX_SCHEMA_COLUMNS, Schema, SchemaError,
    SchemaFamily, prepare_report, prepare_report_with_resource_metadata,
    project_view_with_resource_metadata,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::error::Error;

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
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: subject,
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period: 17,
        envelope,
    })?)
}

fn known_column<'a>(
    plan: &'a super::schema::ParquetReportPlan,
    family: SchemaFamily,
    name: &str,
) -> Option<(usize, usize)> {
    plan.statistics(family)
        .columns()
        .iter()
        .find(|column| column.column() == name)
        .map(|column| (column.known_rows(), column.null_rows()))
}

#[test]
fn fixed_schema_and_preflight_keep_known_and_unknown_values_distinct() -> Result<(), Box<dyn Error>>
{
    let key = resource_key("i-0abc1234")?;
    let unknown_key = resource_key("i-0unknown")?;
    let source = b"cur://aws/account-a/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let unknown_coverage = [ResourceCoverageEvidence::new(
        &unknown_key,
        Eligibility::Unknown,
        false,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let unknown_links = [(&unknown_key, source.as_slice())];
    let findings = [&finding];
    let no_findings: [&Finding; 0] = [];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "known",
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
    let view = builder.finish();
    let plan = prepare_report(&view)?;
    assert_eq!(plan.schema_version().number(), 1);
    assert_eq!(plan.statistics(SchemaFamily::Resource).row_count(), 2);
    assert_eq!(plan.statistics(SchemaFamily::Finding).row_count(), 1);
    assert_eq!(plan.statistics(SchemaFamily::FindingSummary).row_count(), 2);
    assert!(
        CURRENT_PARQUET_SCHEMA
            .schema(SchemaFamily::FindingSummary)
            .columns()
            .iter()
            .filter(|column| column.name() != "findings.section_id")
            .all(|column| column.is_nullable() && column.is_unknown_capable())
    );
    assert_eq!(plan.statistics(SchemaFamily::Coverage).row_count(), 2);
    assert_eq!(
        known_column(&plan, SchemaFamily::Resource, "resource.account_id"),
        Some((2, 0))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::Resource, "ownership.owner"),
        Some((0, 2))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::Finding, "finding.amount_micros"),
        Some((1, 0))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::FindingSummary, "findings.count"),
        Some((1, 1))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::FindingSummary, "findings.fresh_count"),
        Some((1, 1))
    );
    assert_eq!(
        known_column(
            &plan,
            SchemaFamily::FindingSummary,
            "findings.partial_count"
        ),
        Some((1, 1))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::FindingSummary, "findings.stale_count"),
        Some((1, 1))
    );
    assert_eq!(
        known_column(
            &plan,
            SchemaFamily::FindingSummary,
            "findings.no_coverage_count"
        ),
        Some((1, 1))
    );
    assert_eq!(
        known_column(
            &plan,
            SchemaFamily::FindingSummary,
            "findings.unreadable_count"
        ),
        Some((1, 1))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::Coverage, "coverage.eligible_resources"),
        Some((1, 1))
    );
    let batch = super::schema::project_view(&view)?;
    let known_summary = batch
        .finding_summaries()
        .find(|row| row.section_id() == "known")
        .ok_or("missing known finding summary")?;
    let unknown_summary = batch
        .finding_summaries()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown finding summary")?;
    assert_eq!(
        (known_summary.count(), known_summary.fresh_count()),
        (Some(1), Some(1))
    );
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
    let unknown = batch
        .resource_rows()
        .find(|row| row.resource() == &unknown_key)
        .ok_or("missing unknown resource row")?;
    assert_eq!(unknown.account_id(), "123456789012");
    assert_eq!(unknown.id(), "i-0unknown");
    assert_eq!((unknown.eligibility(), unknown.observed()), (None, false));
    assert_eq!((unknown.owner(), unknown.lifecycle_status()), (None, None));
    let next_unknown_coverage = batch
        .coverage_rows()
        .find(|row| row.section_id() == "unknown")
        .ok_or("missing unknown coverage row")?;
    assert_eq!(next_unknown_coverage.unknown_resources(), 1);
    assert_eq!(next_unknown_coverage.eligible_resources(), None);
    assert_eq!(
        CURRENT_PARQUET_SCHEMA
            .schema(SchemaFamily::Resource)
            .columns()[0]
            .data_type(),
        ColumnType::Utf8
    );
    assert!(
        CURRENT_PARQUET_SCHEMA
            .schema(SchemaFamily::Resource)
            .columns()
            .iter()
            .all(|column| !column.is_unknown_capable() || column.is_nullable())
    );
    Ok(())
}

#[test]
fn metadata_mismatch_rejects_without_stale_success_and_valid_metadata_recovers()
-> Result<(), Box<dyn Error>> {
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
        id: "metadata",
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
    let successful = prepare_report(&view)?;
    let wrong = resource_key("i-0other")?;
    let rejected_rows = [super::schema::ParquetResourceMetadata::new(
        &wrong,
        super::schema::ResourceIdentityMetadata::new(None, None, None, None),
        super::schema::ResourceLifecycleMetadata::new(None, None, None, None),
    )];
    assert_eq!(
        prepare_report_with_resource_metadata(&view, &rejected_rows),
        Err(SchemaError::ResourceMetadataMismatch)
    );
    assert_eq!(successful.statistics(SchemaFamily::Resource).row_count(), 1);
    let valid_rows = [super::schema::ParquetResourceMetadata::new(
        &key,
        super::schema::ResourceIdentityMetadata::new(None, None, None, None),
        super::schema::ResourceLifecycleMetadata::new(None, None, None, None),
    )];
    let recovered_batch = project_view_with_resource_metadata(&view, &valid_rows)?;
    let resource_row = recovered_batch
        .resource_rows()
        .next()
        .ok_or("missing resource row")?;
    assert_eq!(resource_row.account_id(), "123456789012");
    assert_eq!(resource_row.region(), "us-east-1");
    assert_eq!(resource_row.kind(), "AWS::EC2::Instance");
    assert_eq!(resource_row.id(), "i-0abc1234");
    let recovered = prepare_report_with_resource_metadata(&view, &valid_rows)?;
    assert_eq!(recovered.statistics(SchemaFamily::Resource).row_count(), 1);
    assert_eq!(
        known_column(&recovered, SchemaFamily::Resource, "resource.account_id"),
        Some((1, 0))
    );
    assert_eq!(
        known_column(&recovered, SchemaFamily::Resource, "ownership.owner"),
        Some((0, 1))
    );
    assert_eq!(
        known_column(&recovered, SchemaFamily::Resource, "resource.observed"),
        Some((1, 0))
    );
    Ok(())
}

#[test]
fn empty_view_retains_all_schemas_with_zero_rows() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let plan = prepare_report(&view)?;
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        assert_eq!(plan.statistics(family).row_count(), 0);
        assert_eq!(plan.schema(family), CURRENT_PARQUET_SCHEMA.schema(family));
        assert!(
            plan.statistics(family)
                .columns()
                .iter()
                .all(|column| { column.known_rows() == 0 && column.null_rows() == 0 })
        );
    }
    Ok(())
}

#[test]
fn partial_sections_keep_known_present_finding_counts() -> Result<(), Box<dyn Error>> {
    let key = resource_key("i-0abc1234")?;
    let source = b"cur://aws/account-a/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let findings = [&finding];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "partial",
        status: SectionStatus::Partial,
        findings: &findings,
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
    assert_eq!(
        known_column(&plan, SchemaFamily::FindingSummary, "findings.count"),
        Some((1, 0))
    );
    assert_eq!(
        known_column(&plan, SchemaFamily::FindingSummary, "findings.fresh_count"),
        Some((1, 0))
    );
    for name in [
        "findings.partial_count",
        "findings.stale_count",
        "findings.no_coverage_count",
        "findings.unreadable_count",
    ] {
        assert_eq!(
            known_column(&plan, SchemaFamily::FindingSummary, name),
            Some((0, 1))
        );
    }
    let batch = super::schema::project_view(&view)?;
    let summary = batch
        .finding_summaries()
        .next()
        .ok_or("missing partial summary")?;
    assert_eq!((summary.count(), summary.fresh_count()), (Some(1), Some(1)));
    assert_eq!(
        (
            summary.partial_count(),
            summary.stale_count(),
            summary.no_coverage_count(),
            summary.unreadable_count()
        ),
        (None, None, None, None),
    );
    assert_eq!(plan.statistics(SchemaFamily::Coverage).row_count(), 1);
    Ok(())
}

#[test]
fn finding_amount_statistics_preserve_known_zero_and_absent() -> Result<(), Box<dyn Error>> {
    let zero_key = resource_key("i-zero")?;
    let absent_key = resource_key("i-absent")?;
    let source = b"cur://aws/account-a/2026-12";
    let mut findings = Vec::new();
    for (subject, coverage_class, reason, basis) in [
        (
            b"i-zero".as_slice(),
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
        (
            b"i-absent".as_slice(),
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    ] {
        findings.push(Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 17,
            envelope: Envelope::new(&crate::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
                coverage_class,
                reason_code: reason,
                observed_at_ms: 1_735_689_600_000,
                confidence_permille: 1000,
                amount_basis: basis,
            })?,
        })?);
    }
    let findings_iter: Vec<_> = findings.iter().collect();
    let coverage = [
        ResourceCoverageEvidence::new(&zero_key, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&absent_key, Eligibility::Eligible, true, source),
    ];
    let links = [
        (&zero_key, source.as_slice()),
        (&absent_key, source.as_slice()),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "amounts",
        status: SectionStatus::Partial,
        findings: &findings_iter,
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
    let view = builder.finish();
    let plan = prepare_report(&view)?;
    assert_eq!(plan.statistics(SchemaFamily::Finding).row_count(), 2);
    assert_eq!(
        known_column(&plan, SchemaFamily::Finding, "finding.amount_micros"),
        Some((1, 1))
    );
    let batch = super::schema::project_view(&view)?;
    for (key, expected) in [(&zero_key, Some(0)), (&absent_key, None)] {
        let row = batch
            .finding_rows()
            .find(|row| row.resource() == key)
            .ok_or("missing amount row")?;
        assert_eq!(row.amount_micros(), expected);
    }
    Ok(())
}

#[test]
fn partial_empty_section_does_not_report_zero_findings() -> Result<(), Box<dyn Error>> {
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
            known_column(&plan, SchemaFamily::FindingSummary, name),
            Some((0, 1))
        );
    }
    let batch = super::schema::project_view(&view)?;
    let summary = batch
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

#[test]
fn complete_empty_section_reports_verified_zero_counts() -> Result<(), Box<dyn Error>> {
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
            known_column(&plan, SchemaFamily::FindingSummary, name),
            Some((1, 0))
        );
    }
    let batch = super::schema::project_view(&view)?;
    let summary = batch
        .finding_summaries()
        .next()
        .ok_or("missing complete summary")?;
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
fn required_unknown_column_is_rejected_after_valid_schema_and_recovers()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("i-0abc1234")?;
    let source = b"cur://aws/account-a/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let findings = [&finding];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "consumer",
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
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    let valid = [Column::new("known", ColumnType::Utf8, false, false)];
    assert_eq!(Schema::try_new(&valid)?.columns(), valid.as_slice());
    let successful = prepare_report(&view)?;
    let invalid = [Column::new("unknown", ColumnType::UInt32, false, true)];
    assert_eq!(
        Schema::try_new(&invalid),
        Err(SchemaError::UnknownFieldMustBeNullable { field: "unknown" })
    );
    assert_eq!(
        successful.schema(SchemaFamily::Resource),
        CURRENT_PARQUET_SCHEMA.schema(SchemaFamily::Resource)
    );
    let recovered = [Column::new("unknown", ColumnType::UInt32, true, true)];
    assert_eq!(Schema::try_new(&recovered)?.columns(), recovered.as_slice());
    let recovered_plan = prepare_report(&view)?;
    assert_eq!(
        recovered_plan.schema(SchemaFamily::Finding),
        CURRENT_PARQUET_SCHEMA.schema(SchemaFamily::Finding)
    );
    Ok(())
}

proptest! {
    #[test]
    fn unknown_values_require_nullable_columns(nullable: bool, unknown_capable: bool) {
        let columns = [Column::new("field", ColumnType::UInt32, nullable, unknown_capable)];
        prop_assert_eq!(Schema::try_new(&columns).is_ok(), !unknown_capable || nullable);
    }

    #[test]
    fn schema_column_count_stays_bounded(count in 0usize..=MAX_SCHEMA_COLUMNS + 1) {
        let columns = vec![Column::new("known", ColumnType::Boolean, false, false); count];
        prop_assert_eq!(Schema::try_new(&columns).is_ok(), count <= MAX_SCHEMA_COLUMNS);
    }
}
