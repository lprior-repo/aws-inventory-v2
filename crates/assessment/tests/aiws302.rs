//! Consumer evidence for the public WS302 assessment boundary.
//!
//! No integrated S3 catalog resolver is available in this leaf. The deployed
//! examples therefore remain unpriced, and no currency or savings claim is emitted.

use std::error::Error;

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

use inventory_assessment::evidence::fact::{
    AmountBasis, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference, Finding,
    FindingLog, StableId,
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
    PolicyFinding, PolicyFindingReportError, PolicyObservationInput, S3Rates, UnpricedReason,
    VersioningState, assess, assess_observation, policy_for, project_policy_findings,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const RULE_VERSION: &[u8] = b"1";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn period_reference(period: u64) -> Result<EvidenceReference, std::num::TryFromIntError> {
    u8::try_from(period % 256).map(|byte| EvidenceReference::from_bytes([byte; 32]))
}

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

fn stale_at_age(age: Option<i128>, protection: BucketProtection) -> BucketEvidence {
    BucketEvidence {
        protection,
        oldest_noncurrent_age_days: age,
        ..stale_evidence()
    }
}

fn markers_at_count(
    count: Option<i128>,
    lifecycle: Option<bool>,
    protection: BucketProtection,
) -> BucketEvidence {
    BucketEvidence {
        protection,
        expired_delete_marker_count: count,
        expired_delete_marker_lifecycle_enabled: lifecycle,
        ..marker_evidence()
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
    publish_unpriced_with_context(check, evidence, resource, period, context)
}

fn publish_unpriced_with_context(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &ResourceKey,
    period: u64,
    context: EvidenceContext,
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
    let policy_result = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: period_reference(period)?,
        period,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let published_assessment = policy_result.assessment();
    assert_eq!(published_assessment.remediation, None);
    let mut log = FindingLog::new();
    assert_eq!(log.record(policy_result.finding())?, DedupOutcome::Added);
    assert!(matches!(
        log.record(policy_result.finding())?,
        DedupOutcome::Duplicate { .. }
    ));
    assert_eq!(log.entries().len(), 1);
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
        .ok_or_else(|| std::io::Error::other("published WS302 evidence should have a finding"))?;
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
    if published_assessment.outcome != AssessmentOutcome::Unpriced(UnpricedReason::NotEligible) {
        let incomplete_evidence = match check {
            CheckId::StaleNoncurrentVersions => BucketEvidence {
                oldest_noncurrent_age_days: None,
                ..evidence
            },
            CheckId::ExpiredDeleteMarkers => BucketEvidence {
                expired_delete_marker_count: None,
                ..evidence
            },
        };
        let adverse_result = assess_observation(PolicyObservationInput {
            check,
            evidence: incomplete_evidence,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: period_reference(period.wrapping_add(2))?,
            period: period.wrapping_add(2),
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            observed_at_ms: OBSERVED_AT_MS + 2,
            confidence_permille: 1000,
        })?;
        assert!(matches!(
            project_policy_findings(&view, &safe, &[adverse_result]),
            Err(PolicyFindingReportError::FindingNotInView)
        ));

        let counterexample = match check {
            CheckId::StaleNoncurrentVersions => BucketEvidence {
                versioning: VersioningState::Suspended,
                ..evidence
            },
            CheckId::ExpiredDeleteMarkers => BucketEvidence {
                versioning: VersioningState::Unversioned,
                ..evidence
            },
        };
        let rejected = assess_observation(PolicyObservationInput {
            check,
            evidence: counterexample,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: period_reference(period.wrapping_add(1))?,
            period: period.wrapping_add(1),
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            observed_at_ms: OBSERVED_AT_MS + 1,
            confidence_permille: 1000,
        })?;
        assert!(matches!(
            project_policy_findings(&view, &safe, &[rejected]),
            Err(PolicyFindingReportError::IneligibleFinding)
        ));
    }
    let duplicate_policy_findings = [policy_result, policy_result];
    let duplicate_projection = project_policy_findings(&view, &safe, &duplicate_policy_findings)?;
    assert_eq!(duplicate_projection.rows().len(), 1);
    let policy_findings = [policy_result];
    let policy_projection = project_policy_findings(&view, &safe, &policy_findings)?;
    assert_eq!(policy_projection.rows().len(), 1);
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
        .ok_or_else(|| {
            std::io::Error::other("published unpriced evidence should bind a savings row")
        })?;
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: RngSeed::Fixed(0xA1_30_02),
        ..ProptestConfig::default()
    })]
    #[test]
    fn bounded_policy_evidence_keeps_id_and_outcome_through_consumer(
        marker_check in any::<bool>(),
        stale_age_present in any::<bool>(),
        stale_age in 88i128..=92,
        stale_gib in 0i128..=2,
        marker_count in 998i128..=1002,
        marker_lifecycle in any::<Option<bool>>(),
    ) {
        let (check, evidence, expected) = if marker_check {
            let evidence = markers_at_count(
                Some(marker_count),
                marker_lifecycle,
                BucketProtection::Unprotected,
            );
            let expected = match marker_lifecycle {
                None => UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
                Some(false) => UnpricedReason::NotEligible,
                Some(true) if marker_count < 1000 => UnpricedReason::NotEligible,
                Some(true) => UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
            };
            (CheckId::ExpiredDeleteMarkers, evidence, expected)
        } else {
            let evidence = stale_at_age(
                stale_age_present.then_some(stale_age),
                BucketProtection::Unprotected,
            );
            let expected = if !stale_age_present {
                UnpricedReason::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
            } else if stale_age < 90 || stale_gib < 1 {
                UnpricedReason::NotEligible
            } else {
                UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate)
            };
            let evidence = BucketEvidence {
                noncurrent_gib: Some(stale_gib),
                ..evidence
            };
            (CheckId::StaleNoncurrentVersions, evidence, expected)
        };

        let expected_id = match check {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        };
        let assessed = assessment(check, evidence);
        prop_assert_eq!(assessed.check, check);
        prop_assert_eq!(assessed.id, expected_id);
        prop_assert_eq!(assessed.evidence, evidence);
        prop_assert_eq!(assessed.outcome, AssessmentOutcome::Unpriced(expected));
        prop_assert_eq!(assessed.remediation, None);

        let report = publish_unpriced(check, evidence, &resource_key().map_err(|error| {
            TestCaseError::fail(error.to_string())
        })?, 91);
        if expected == UnpricedReason::NotEligible {
            prop_assert!(matches!(
                report,
                Err(error)
                    if error.downcast_ref::<PolicyFindingReportError>()
                        == Some(&PolicyFindingReportError::IneligibleFinding)
            ));
        } else {
            let (policy_result, ..) = report.map_err(|error| {
                TestCaseError::fail(error.to_string())
            })?;
            prop_assert_eq!(policy_result.assessment().check, check);
            prop_assert_eq!(policy_result.assessment().id, expected_id);
            prop_assert_eq!(policy_result.assessment().evidence, evidence);
            prop_assert_eq!(
                policy_result.assessment().outcome,
                AssessmentOutcome::Unpriced(expected)
            );
            prop_assert_eq!(policy_result.finding().rule_id(), expected_id.as_bytes());
            prop_assert_eq!(policy_result.finding().period(), 91);
        }
    }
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
fn duplicate_evidence_projects_once_per_subject_and_check() -> Result<(), Box<dyn Error>> {
    let first_resource = resource_key()?;
    let second_resource = ResourceKey {
        id: ResourceId::parse("second-versioned-archive")?,
        ..first_resource.clone()
    };
    let check = CheckId::StaleNoncurrentVersions;
    let evidence = stale_evidence();
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let first = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: first_resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([60; 32]),
        period: 60,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let second = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: second_resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([61; 32]),
        period: 60,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;

    let mut log = FindingLog::new();
    assert_eq!(log.record(first.finding())?, DedupOutcome::Added);
    assert!(matches!(
        log.record(first.finding())?,
        DedupOutcome::Duplicate { .. }
    ));
    assert_eq!(log.record(second.finding())?, DedupOutcome::Added);
    assert_eq!(log.entries().len(), 2);
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| {
            let resource = if finding.subject_key() == first_resource.id.as_str().as_bytes() {
                &first_resource
            } else {
                &second_resource
            };
            FindingResourceBinding::new(*finding, resource)
        })
        .collect();
    let source = policy_for(check).aws_source.as_bytes();
    let links = [(&first_resource, source), (&second_resource, source)];
    let coverage = [
        ResourceCoverageEvidence::new(&first_resource, Eligibility::Eligible, false, source),
        ResourceCoverageEvidence::new(&second_resource, Eligibility::Eligible, false, source),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: policy_for(check).id,
            status: SectionStatus::Unavailable,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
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
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?;
    let policy_findings = [first, first, second];
    let projection = project_policy_findings(&view, &safe, &policy_findings)?;
    assert_eq!(projection.rows().len(), 2);
    assert!(
        projection
            .rows()
            .iter()
            .all(|row| row.policy_finding().assessment().id == policy_for(check).id)
    );
    assert!(
        projection
            .rows()
            .iter()
            .any(|row| row.policy_finding().finding().subject_key() == b"versioned-archive")
    );
    assert!(projection.rows().iter().any(|row| {
        row.policy_finding().finding().subject_key() == b"second-versioned-archive"
    }));
    assert!(
        projection
            .rows()
            .iter()
            .all(|row| row.row().period() == Some(60))
    );
    Ok(())
}

#[test]
fn positive_adverse_recovery_remains_check_and_evidence_bound() -> Result<(), Box<dyn Error>> {
    assert!(EvidenceContext::known(Eligibility::Eligible, b"").is_err());
    let resource = resource_key()?;
    let cases = [
        (
            CheckId::StaleNoncurrentVersions,
            BucketEvidence {
                noncurrent_gib: Some(1),
                ..stale_at_age(Some(90), BucketProtection::Unprotected)
            },
            stale_at_age(None, BucketProtection::Unprotected),
            NotAssessedReason::MissingNoncurrentAge,
            "ws302.stale_noncurrent_versions",
        ),
        (
            CheckId::ExpiredDeleteMarkers,
            markers_at_count(Some(1000), Some(true), BucketProtection::Unprotected),
            markers_at_count(None, Some(true), BucketProtection::Unprotected),
            NotAssessedReason::MissingMarkerCount,
            "ws302.expired_delete_markers",
        ),
    ];

    for (index, (check, accepted, adverse, adverse_reason, stable_id)) in
        cases.into_iter().enumerate()
    {
        let accepted_period = 50 + u64::try_from(index)? * 3;
        let (success, ..) = publish_unpriced(check, accepted, &resource, accepted_period)?;
        assert_eq!(success.assessment().id, stable_id);
        assert_eq!(success.assessment().evidence, accepted);
        assert_eq!(
            success.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(match check {
                CheckId::StaleNoncurrentVersions => NotAssessedReason::MissingStaleRate,
                CheckId::ExpiredDeleteMarkers => NotAssessedReason::MissingMarkerRate,
            }))
        );

        let (unknown, ..) = publish_unpriced(check, adverse, &resource, accepted_period + 1)?;
        assert_eq!(unknown.assessment().id, stable_id);
        assert_eq!(unknown.assessment().evidence, adverse);
        assert_eq!(
            unknown.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(adverse_reason))
        );

        let missing_scope = assess_observation(PolicyObservationInput {
            check,
            evidence: accepted,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([34; 32]),
            period: accepted_period + 2,
            context: EvidenceContext::unknown_scope(Eligibility::Eligible),
            observed_at_ms: OBSERVED_AT_MS + 2,
            confidence_permille: 1000,
        })?;
        assert_eq!(missing_scope.assessment().evidence, accepted);
        assert_eq!(
            missing_scope.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(match check {
                CheckId::StaleNoncurrentVersions => NotAssessedReason::MissingStaleRate,
                CheckId::ExpiredDeleteMarkers => NotAssessedReason::MissingMarkerRate,
            }))
        );
        assert_eq!(
            missing_scope.finding().envelope().context().scope(),
            inventory_assessment::evidence::fact::ResourceScope::Unknown
        );
        let (scope_result, ..) = publish_unpriced_with_context(
            check,
            accepted,
            &resource,
            accepted_period + 2,
            EvidenceContext::unknown_scope(Eligibility::Eligible),
        )?;
        assert_eq!(scope_result.assessment().id, stable_id);
        assert_eq!(scope_result.assessment().evidence, accepted);
        assert_eq!(
            scope_result.finding().envelope().context().scope(),
            inventory_assessment::evidence::fact::ResourceScope::Unknown
        );

        let (recovered, ..) = publish_unpriced(check, accepted, &resource, accepted_period + 3)?;
        assert_eq!(recovered.assessment().id, stable_id);
        assert_eq!(recovered.assessment().evidence, accepted);
        assert_eq!(
            recovered.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(match check {
                CheckId::StaleNoncurrentVersions => NotAssessedReason::MissingStaleRate,
                CheckId::ExpiredDeleteMarkers => NotAssessedReason::MissingMarkerRate,
            }))
        );
        assert_eq!(recovered.finding().period(), accepted_period + 3);
        assert_eq!(
            recovered
                .finding()
                .selected_provenance()
                .evidence_reference(),
            period_reference(accepted_period + 3)?
        );
        assert_eq!(recovered.finding().rule_id(), stable_id.as_bytes());
    }
    Ok(())
}

#[test]
fn threshold_and_retention_controls_are_preserved_at_report_boundary() -> Result<(), Box<dyn Error>>
{
    let resource = resource_key()?;
    for age in [89, 90, 91] {
        let evidence = BucketEvidence {
            noncurrent_gib: Some(1),
            ..stale_at_age(Some(age), BucketProtection::Unprotected)
        };
        let report = publish_unpriced(
            CheckId::StaleNoncurrentVersions,
            evidence,
            &resource,
            60 + u64::try_from(age)?,
        );
        if age == 89 {
            assert!(matches!(
                report,
                Err(error)
                    if error.downcast_ref::<PolicyFindingReportError>()
                        == Some(&PolicyFindingReportError::IneligibleFinding)
            ));
        } else {
            let (result, ..) = report?;
            assert_eq!(result.assessment().evidence, evidence);
            assert_eq!(
                result.assessment().outcome,
                AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                    NotAssessedReason::MissingStaleRate
                ))
            );
        }
    }

    for count in [999, 1000, 1001] {
        let evidence = markers_at_count(Some(count), Some(true), BucketProtection::Unprotected);
        let report = publish_unpriced(
            CheckId::ExpiredDeleteMarkers,
            evidence,
            &resource,
            70 + u64::try_from(count)?,
        );
        if count == 999 {
            assert!(matches!(
                report,
                Err(error)
                    if error.downcast_ref::<PolicyFindingReportError>()
                        == Some(&PolicyFindingReportError::IneligibleFinding)
            ));
        } else {
            let (result, ..) = report?;
            assert_eq!(result.assessment().evidence, evidence);
            assert_eq!(
                result.assessment().outcome,
                AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                    NotAssessedReason::MissingMarkerRate
                ))
            );
        }
    }

    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
    ] {
        let stale = stale_at_age(Some(95), protection);
        let (stale_result, ..) =
            publish_unpriced(CheckId::StaleNoncurrentVersions, stale, &resource, 80)?;
        assert_eq!(stale_result.assessment().evidence, stale);
        assert_eq!(stale_result.assessment().remediation, None);

        let markers = markers_at_count(Some(2500), Some(true), protection);
        let (marker_result, ..) =
            publish_unpriced(CheckId::ExpiredDeleteMarkers, markers, &resource, 81)?;
        assert_eq!(marker_result.assessment().evidence, markers);
        assert_eq!(marker_result.assessment().remediation, None);
    }
    Ok(())
}

#[test]
fn missing_marker_lifecycle_and_active_counterexample_remain_unpriced() -> Result<(), Box<dyn Error>>
{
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
        &resource_key()?,
        19,
    )?;
    assert_eq!(
        projected_missing_lifecycle,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    let (_, _, _, _, _, _, _, _, projected_missing_rate) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        marker_evidence(),
        &resource_key()?,
        20,
    )?;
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
    assert!(matches!(
        publish_unpriced(
            CheckId::StaleNoncurrentVersions,
            disabled,
            &resource_key()?,
            22,
        ),
        Err(error)
            if error.downcast_ref::<PolicyFindingReportError>()
                == Some(&PolicyFindingReportError::IneligibleFinding)
    ));
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(result.remediation, None);

    let unversioned = BucketEvidence {
        versioning: VersioningState::Unversioned,
        ..marker_evidence()
    };
    let marker_result = assessment(CheckId::ExpiredDeleteMarkers, unversioned);
    assert!(matches!(
        publish_unpriced(
            CheckId::ExpiredDeleteMarkers,
            unversioned,
            &resource_key()?,
            23,
        ),
        Err(error)
            if error.downcast_ref::<PolicyFindingReportError>()
                == Some(&PolicyFindingReportError::IneligibleFinding)
    ));
    assert_eq!(
        marker_result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(marker_result.remediation, None);
    Ok(())
}
