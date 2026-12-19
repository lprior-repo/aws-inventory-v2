//! Consumer evidence for the public WS302 assessment boundary.
//!
//! No integrated S3 catalog resolver is available in this leaf. The deployed
//! examples therefore remain unpriced, and no currency or savings claim is emitted.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    Finding, FindingLog, ObservationInput, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{encode_savings_csv, SAVINGS_CSV_HEADER};
use inventory_assessment::report::redaction::{share_view, RedactionPolicy};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_assessment::waste::ws302::{
    assess, Assessment, AssessmentOutcome, BucketEvidence, BucketProtection, CheckId,
    NotAssessedReason, S3Rates, UnpricedReason, VersioningState,
};

const RULE_VERSION: &[u8] = b"1";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("versioned-archive")?,
    })
}

fn stale_evidence() -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    }
}

fn marker_evidence() -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: Some(2500),
        oldest_marker_age_days: Some(40),
        marker_expire_days: Some(30),
    }
}

fn assessment(check: CheckId, evidence: BucketEvidence) -> Assessment {
    assess(check, evidence, S3Rates::unresolved())
}

fn publish_unpriced(
    assessment: &Assessment,
    resource: &ResourceKey,
    source: &[u8],
    period: u64,
) -> Result<String, Box<dyn Error>> {
    let mut scope = b"aws/".to_vec();
    scope.extend_from_slice(resource.account.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let mut log = FindingLog::new();
    log.record_observation(ObservationInput {
        rule_id: assessment.id.as_bytes(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([period as u8; 32]),
        period,
        context,
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Absent,
    })?;
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(*finding, resource))
        .collect();
    let links = [(resource, source)];
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        false,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: assessment.id,
            status: SectionStatus::Unavailable,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known { eligible: 1, observed: 0 },
            default_resources: ResourceDenominator::Known { eligible: 0, observed: 0 },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(&view, &RedactionPolicy::new(&accounts, &resources, &contacts))?;
    Ok(encode_savings_csv(&view, &safe, &[])?)
}

#[test]
fn stale_noncurrent_deployed_example_is_unpriced_without_s3_catalog_rate() -> Result<(), Box<dyn Error>> {
    let result = assessment(CheckId::StaleNoncurrentVersions, stale_evidence());
    assert_eq!(result.id, "ws302.stale_noncurrent_versions");
    assert_eq!(result.evidence, stale_evidence());
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingStaleRate
    )));
    assert_eq!(result.remediation, None);

    let csv = publish_unpriced(
        &result,
        &resource_key()?,
        b"s3:GetBucketVersioning+s3:ListObjectVersions",
        17,
    )?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn expired_markers_deployed_example_is_unpriced_without_s3_catalog_rate() -> Result<(), Box<dyn Error>> {
    let result = assessment(CheckId::ExpiredDeleteMarkers, marker_evidence());
    assert_eq!(result.id, "ws302.expired_delete_markers");
    assert_eq!(result.evidence, marker_evidence());
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingMarkerRate
    )));
    assert_eq!(result.remediation, None);

    let csv = publish_unpriced(
        &result,
        &resource_key()?,
        b"s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration",
        18,
    )?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn quantities_below_full_priced_unit_do_not_create_price_findings() {
    let zero_gib = BucketEvidence {
        noncurrent_gib: Some(0),
        ..stale_evidence()
    };
    assert_eq!(
        assessment(CheckId::StaleNoncurrentVersions, zero_gib).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );

    let partial_thousand = BucketEvidence {
        delete_marker_count: Some(999),
        ..marker_evidence()
    };
    assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, partial_thousand).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    let complete_thousand = BucketEvidence {
        delete_marker_count: Some(1000),
        ..marker_evidence()
    };
    assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, complete_thousand).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
}

#[test]
fn missing_interval_and_active_counterexample_remain_unpriced() {
    let no_window = BucketEvidence { marker_expire_days: None, ..marker_evidence() };
    assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, no_window).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerWindow
        ))
    );
    let disabled = BucketEvidence { versioning: VersioningState::Suspended, ..stale_evidence() };
    let result = assessment(CheckId::StaleNoncurrentVersions, disabled);
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotEligible));
    assert_eq!(result.remediation, None);
}
