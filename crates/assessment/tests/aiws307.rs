use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::waste::ws307::{
    AssessmentInput, CheckId, Classification, Consumed, DependencyScope, HygieneEvidence,
    NotAssessedReason, NotEligibleReason, ResourceKind, assess, assess_report, consume,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

const CHECKS: [CheckId; 2] = [CheckId::InventoryDestination, CheckId::AnalyticsExport];
const SOURCE: &[u8] = b"aws-config://s3-bucket";
const SUBJECT: [u8; 16] = [31; 16];

fn scope_for(check: CheckId) -> DependencyScope {
    match check {
        CheckId::InventoryDestination => DependencyScope::InventoryDestination,
        CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
    }
}

fn evidence_for(check: CheckId, observation: Option<i128>) -> HygieneEvidence {
    HygieneEvidence {
        successful_deliveries: match check {
            CheckId::InventoryDestination => observation,
            CheckId::AnalyticsExport => None,
        },
        export_reads: match check {
            CheckId::InventoryDestination => None,
            CheckId::AnalyticsExport => observation,
        },
        retained_gib: 30,
        lookback_days: 14,
        retention_lock: false,
    }
}

fn input_for(check: CheckId, evidence: HygieneEvidence) -> AssessmentInput {
    AssessmentInput {
        subject_key: SUBJECT,
        kind: ResourceKind::S3Bucket,
        dependency_scope: Some(scope_for(check)),
        evidence,
    }
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("shared-bucket")?,
    })
}

fn finding(check: CheckId, version: &[u8], reference: u8) -> Result<Finding, Box<dyn Error>> {
    let key = resource_key()?;
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        version,
        key.id.as_str().as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([reference; 32]),
        7,
        envelope,
    )?)
}

fn with_report<T>(
    findings: &[Finding],
    run: impl FnOnce(&AssessmentView<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let key = resource_key()?;
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "s3",
        status: SectionStatus::Partial,
        findings: &finding_refs,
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
    let view = builder.finish();
    run(&view)
}

#[test]
fn deployed_ids_public_assessment_and_consumer_are_isolated_and_recover() {
    for check in CHECKS {
        let valid_input = input_for(check, evidence_for(check, Some(0)));
        let valid = assess(check, valid_input);
        let unknown = Classification::NotAssessed(NotAssessedReason::MissingRate);
        assert_eq!(valid.subject_key(), SUBJECT);
        assert_eq!(valid.check(), check);
        assert_eq!(valid.evidence(), valid_input.evidence);
        assert_eq!(valid.rate_per_gib_month(), None);
        assert_eq!(valid.classification(), unknown);
        assert_eq!(
            consume(&[valid, valid], SUBJECT, check),
            Consumed::Deduplicated {
                result: valid,
                duplicates: 1,
            }
        );

        let missing_observation = assess(check, input_for(check, evidence_for(check, None)));
        assert_eq!(
            missing_observation.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            consume(&[valid, missing_observation], SUBJECT, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(
            consume(&[missing_observation], SUBJECT, check),
            Consumed::Deduplicated {
                result: missing_observation,
                duplicates: 0,
            }
        );

        let active = assess(check, input_for(check, evidence_for(check, Some(1))));
        let active_result = Classification::NotEligible(NotEligibleReason::Active);
        assert_eq!(active.classification(), active_result);
        assert_eq!(
            consume(&[valid, active], SUBJECT, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(
            consume(&[active], SUBJECT, check),
            Consumed::Deduplicated {
                result: active,
                duplicates: 0,
            }
        );

        let missing_scope = assess(
            check,
            AssessmentInput {
                dependency_scope: None,
                ..valid_input
            },
        );
        assert_eq!(
            missing_scope.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        let missing_window = assess(
            check,
            AssessmentInput {
                evidence: HygieneEvidence {
                    lookback_days: 0,
                    ..valid_input.evidence
                },
                ..valid_input
            },
        );
        assert_eq!(
            missing_window.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
        );

        let recovered = assess(check, valid_input);
        assert_eq!(recovered, valid);
        assert_eq!(
            consume(&[recovered], SUBJECT, check),
            Consumed::Deduplicated {
                result: recovered,
                duplicates: 0,
            }
        );
    }
}

#[test]
fn deployed_report_consumer_preserves_duplicate_conflict_and_recovery_per_id()
-> Result<(), Box<dyn Error>> {
    for (index, check) in CHECKS.into_iter().enumerate() {
        let reference = u8::try_from(index + 1)?;
        let same = finding(check, b"1", reference)?;
        let distinct = finding(check, b"2", reference + 1)?;

        with_report(&[same, same], |view| {
            assert_eq!(view.findings().count(), 2);
            let assessments = assess_report(view)?;
            assert_eq!(assessments.len(), 1);
            let item = assessments.first().ok_or("missing S3 assessment")?;
            assert_eq!(item.resource.id.as_str(), "shared-bucket");
            assert_eq!(item.period, 7);
            assert_eq!(item.findings, [same, same]);
            let Consumed::Deduplicated {
                result,
                duplicates: 1,
            } = item.outcome
            else {
                return Err("identical report evidence must deduplicate".into());
            };
            assert_eq!(result.check(), check);
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(result.evidence().successful_deliveries, None);
            assert_eq!(result.evidence().export_reads, None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
            Ok(())
        })?;

        with_report(&[same, distinct], |view| {
            let assessments = assess_report(view)?;
            assert_eq!(assessments.len(), 1);
            let item = assessments.first().ok_or("missing adverse assessment")?;
            assert_eq!(item.findings.len(), 2);
            assert!(matches!(item.outcome, Consumed::Conflict { count: 2 }));
            Ok(())
        })?;

        with_report(&[same], |view| {
            let assessments = assess_report(view)?;
            assert_eq!(assessments.len(), 1);
            let item = assessments.first().ok_or("missing recovered assessment")?;
            assert_eq!(item.findings, [same]);
            let Consumed::Deduplicated {
                result,
                duplicates: 0,
            } = item.outcome
            else {
                return Err("recovered report evidence must publish one result".into());
            };
            assert_eq!(result.check(), check);
            assert_eq!(result.rate_per_gib_month(), None);
            assert_eq!(
                result.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
            );
            Ok(())
        })?;
    }
    Ok(())
}
