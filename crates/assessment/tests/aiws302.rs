//! Consumer evidence for the public WS302 assessment boundary.
//!
//! No integrated S3 catalog resolver is available in this leaf. The deployed
//! examples therefore remain unpriced, and no currency or savings claim is emitted.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, Eligibility, EvidenceContext, EvidenceReference, Finding, FindingLog, StableId,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, encode_savings_csv,
    rows as savings_rows,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::ws302::{
    Assessment, AssessmentOutcome, BucketEvidence, BucketProtection, CheckId, NotAssessedReason,
    PolicyFinding, PolicyObservationInput, S3Rates, UnpricedReason, VersioningState, assess,
    assess_observation, policy_for, project_policy_findings,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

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
        expired_delete_marker_count: None,
        expired_delete_marker_lifecycle_enabled: None,
    }
}

fn marker_evidence() -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        expired_delete_marker_count: Some(2500),
        expired_delete_marker_lifecycle_enabled: Some(true),
    }
}

fn assessment(check: CheckId, evidence: BucketEvidence) -> Assessment {
    assess(check, evidence, S3Rates::unresolved())
}

fn publish_unpriced(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &ResourceKey,
    period: u64,
) -> Result<
    (
        PolicyFinding,
        String,
        Vec<u8>,
        EvidenceReference,
        StableId,
        StableId,
        EvidenceReference,
        u64,
        AssessmentOutcome,
    ),
    Box<dyn Error>,
> {
    let mut scope = b"aws/".to_vec();
    scope.extend_from_slice(resource.account.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let policy_result = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([period as u8; 32]),
        period,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let published_assessment = policy_result.assessment();
    let mut log = FindingLog::new();
    log.record(policy_result.finding())?;
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(*finding, resource))
        .collect();
    let source = policy_for(check).aws_source.as_bytes();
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
            id: published_assessment.id,
            status: SectionStatus::Unavailable,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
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
    let finding_view = view
        .sections()
        .flat_map(|section| section.findings())
        .next()
        .expect("published WS302 evidence should have a finding");
    let finding_rule_id = finding_view.finding().rule_id().to_vec();
    let finding_id = finding_view.stable_id();
    assert_eq!(finding_view.finding(), policy_result.finding());
    assert_eq!(
        finding_view.finding().rule_id(),
        published_assessment.id.as_bytes()
    );
    assert_eq!(
        finding_view.finding().subject_key(),
        resource.id.as_str().as_bytes()
    );
    assert_eq!(finding_view.finding().period(), period);
    assert_eq!(
        finding_view.finding().evidence_source(),
        policy_for(check).aws_source.as_bytes()
    );
    // The shared fact envelope cannot encode the policy's unresolved-price reason;
    // the public typed assessment below retains that reason and its evidence.
    assert_eq!(
        finding_view.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(policy_result.assessment().check, check);
    assert_eq!(policy_result.assessment().id, published_assessment.id);
    let evidence_reference = finding_view
        .finding()
        .selected_provenance()
        .evidence_reference();
    let recommendation =
        SavingsRecommendationInput::new(finding_view, None, "USD", BillingPeriod::Monthly)?;
    assert_eq!(recommendation.finding_id(), finding_view.stable_id());
    assert_eq!(recommendation.evidence_reference(), evidence_reference);
    assert_eq!(recommendation.evidence_period(), period);
    assert!(recommendation.amount().is_none());
    let recommendations = [recommendation];
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?;
    let policy_findings = [policy_result];
    let policy_projection = project_policy_findings(&view, &safe, &policy_findings)?;
    let projected_row = policy_projection
        .rows()
        .first()
        .ok_or("typed WS302 result missing from public report projection")?;
    assert_eq!(projected_row.policy_finding(), &policy_result);
    let projected_outcome = projected_row.policy_finding().assessment().outcome;
    assert_eq!(projected_row.row().period(), Some(period));
    assert!(projected_row.row().resource_matches(resource));
    let row = savings_rows(&view, &safe, &recommendations)?
        .next()
        .expect("published unpriced evidence should bind a savings row");
    let recommendation_id = row.finding_id();
    let recommendation_evidence = row.evidence_reference();
    let recommendation_period = row.evidence_period();
    assert!(row.amount().is_none());
    assert_eq!(recommendation_id, recommendation.finding_id());
    assert_eq!(recommendation_evidence, evidence_reference);
    assert_eq!(recommendation_period, period);
    Ok((
        policy_result,
        encode_savings_csv(&view, &safe, &recommendations)?,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ))
}

#[test]
fn stale_noncurrent_deployed_example_is_unpriced_without_s3_catalog_rate()
-> Result<(), Box<dyn Error>> {
    let result = assessment(CheckId::StaleNoncurrentVersions, stale_evidence());
    assert_eq!(result.id, "ws302.stale_noncurrent_versions");
    assert_eq!(result.evidence, stale_evidence());
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(result.remediation, None);

    let (
        policy_result,
        csv,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ) = publish_unpriced(
        CheckId::StaleNoncurrentVersions,
        stale_evidence(),
        &resource_key()?,
        17,
    )?;
    // The public policy result carries the exact unpriced reason beside its bound report evidence.
    assert_eq!(
        policy_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(
        projected_outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(policy_result.assessment().id, result.id);
    assert_eq!(policy_result.assessment().evidence, stale_evidence());
    assert_eq!(finding_rule_id, result.id.as_bytes());
    assert_eq!(policy_result.finding().rule_id(), result.id.as_bytes());
    assert_eq!(policy_result.finding().subject_key(), b"versioned-archive");
    assert_eq!(
        policy_result.finding().evidence_source(),
        b"s3:GetBucketVersioning+s3:ListObjectVersions"
    );
    assert_eq!(policy_result.finding().period(), 17);
    assert_eq!(
        policy_result
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([17; 32])
    );
    assert_eq!(
        policy_result.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(evidence_reference, EvidenceReference::from_bytes([17; 32]));
    assert_eq!(recommendation_id, finding_id);
    assert_eq!(recommendation_evidence, evidence_reference);
    assert_eq!(recommendation_period, 17);
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER},,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn expired_markers_deployed_example_is_unpriced_without_s3_catalog_rate()
-> Result<(), Box<dyn Error>> {
    let result = assessment(CheckId::ExpiredDeleteMarkers, marker_evidence());
    assert_eq!(result.id, "ws302.expired_delete_markers");
    assert_eq!(result.evidence, marker_evidence());
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(result.remediation, None);

    let (
        policy_result,
        csv,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        marker_evidence(),
        &resource_key()?,
        18,
    )?;
    // The public policy result carries the exact unpriced reason beside its bound report evidence.
    assert_eq!(
        policy_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(
        projected_outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(policy_result.assessment().id, result.id);
    assert_eq!(policy_result.assessment().evidence, marker_evidence());
    assert_eq!(finding_rule_id, result.id.as_bytes());
    assert_eq!(policy_result.finding().rule_id(), result.id.as_bytes());
    assert_eq!(policy_result.finding().subject_key(), b"versioned-archive");
    assert_eq!(
        policy_result.finding().evidence_source(),
        b"s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration"
    );
    assert_eq!(policy_result.finding().period(), 18);
    assert_eq!(
        policy_result
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([18; 32])
    );
    assert_eq!(
        policy_result.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(evidence_reference, EvidenceReference::from_bytes([18; 32]));
    assert_eq!(recommendation_id, finding_id);
    assert_eq!(recommendation_evidence, evidence_reference);
    assert_eq!(recommendation_period, 18);
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER},,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn missing_marker_lifecycle_and_active_counterexample_remain_unpriced() {
    let unknown_lifecycle = BucketEvidence {
        expired_delete_marker_lifecycle_enabled: None,
        ..marker_evidence()
    };
    assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, unknown_lifecycle).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    let (_, _, _, _, _, _, _, _, projected_missing_lifecycle) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        unknown_lifecycle,
        &resource_key().expect("resource key is valid"),
        19,
    )
    .expect("missing lifecycle evidence should reach the typed report projection");
    assert_eq!(
        projected_missing_lifecycle,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    let (_, _, _, _, _, _, _, _, projected_missing_rate) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        marker_evidence(),
        &resource_key().expect("resource key is valid"),
        20,
    )
    .expect("complete evidence should reach the typed report projection");
    assert_eq!(
        projected_missing_rate,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    let disabled = BucketEvidence {
        versioning: VersioningState::Suspended,
        ..stale_evidence()
    };
    let result = assessment(CheckId::StaleNoncurrentVersions, disabled);
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(result.remediation, None);
}
