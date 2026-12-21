//! Public-boundary evidence for wother07's unpriced hygiene checks.
//!
//! Neither source input contains a validated, region/date/currency-bound price
//! quote. Bare monthly cents therefore cannot become a savings finding.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, ReasonCode,
};
use inventory_assessment::evidence::view::AssessmentView;
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::ShareSafeReport;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wother07::{
    CheckId, Classification, DependencyStatus, EvidenceProvenanceInput, Exclusion,
    NotAssessedReason, OtherEvidence, RecommendationError, ResourceKind,
    batch_recommendation_inputs, prepare_subject,
};
use inventory_assessment::waste::wother07::{assessment_view, recommendation_input};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const ACCOUNT: &str = "123456789012";

fn key(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn provenance(source: &'static [u8]) -> EvidenceProvenanceInput<'static> {
    EvidenceProvenanceInput {
        source,
        reference: EvidenceReference::from_bytes([7; 32]),
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
    }
}

struct PublicCase {
    check: CheckId,
    evidence: OtherEvidence,
    key: ResourceKey,
    provenance: EvidenceProvenanceInput<'static>,
}

fn cases() -> Result<[PublicCase; 2], Box<dyn Error>> {
    Ok([
        PublicCase {
            check: CheckId::IdleMemoryDbCluster,
            evidence: OtherEvidence {
                subject_id: 7_001,
                region_id: 1,
                kind: ResourceKind::MemoryDbCluster,
                observed_signal: Some(0),
                lookback_days: Some(14),
                dependency_scope: Some(DependencyStatus::Complete),
                monthly_cost_cents: Some(4_000),
                exclusion: None,
            },
            key: key("AWS::MemoryDB::Cluster", "memorydb-idle")?,
            provenance: provenance(b"memorydb://DescribeClusters"),
        },
        PublicCase {
            check: CheckId::UnusedRoute53HealthCheck,
            evidence: OtherEvidence {
                subject_id: 9_002,
                region_id: 1,
                kind: ResourceKind::Route53HealthCheck,
                observed_signal: Some(0),
                lookback_days: Some(7),
                dependency_scope: Some(DependencyStatus::Complete),
                monthly_cost_cents: Some(50),
                exclusion: None,
            },
            key: key("AWS::Route53::HealthCheck", "healthcheck-unused")?,
            provenance: provenance(b"route53://ListHealthChecks"),
        },
    ])
}

#[test]
fn raw_cents_do_not_become_savings_for_either_public_policy() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let prepared = batch_recommendation_inputs(
            case.check,
            &[(case.evidence, case.key.clone(), case.provenance)],
        )?;
        assert_eq!(prepared.len(), 1);
        let subject = &prepared[0];
        assert_eq!(
            subject.classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
        let envelope = subject.finding.envelope();
        assert_eq!(envelope.amount_basis(), AmountBasis::Absent);
        assert_eq!(envelope.coverage_class(), CoverageClass::NoCoverage);
        assert_eq!(envelope.reason_code(), ReasonCode::FieldAbsent);
        let view = assessment_view(&subject)?;
        let recommendation = recommendation_input(&view, &subject, "USD")?;
        assert_eq!(recommendation.amount(), None);
        let view_finding = view.findings().next().ok_or("view has no finding")?;
        assert_eq!(
            view_finding.finding().rule_id(),
            case.check.as_str().as_bytes()
        );
        assert_eq!(recommendation.finding_id(), view_finding.stable_id());
        let safe = safe_report(&view)?;
        let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

#[test]
fn missing_observation_scope_or_signal_remains_unknown() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let expected = [
            (
                OtherEvidence {
                    lookback_days: None,
                    ..case.evidence
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                OtherEvidence {
                    dependency_scope: None,
                    ..case.evidence
                },
                NotAssessedReason::MissingDependencyScope,
            ),
            (
                OtherEvidence {
                    observed_signal: None,
                    ..case.evidence
                },
                NotAssessedReason::MissingSignal,
            ),
            (
                OtherEvidence {
                    lookback_days: Some(if case.check == CheckId::IdleMemoryDbCluster {
                        13
                    } else {
                        6
                    }),
                    ..case.evidence
                },
                NotAssessedReason::ShortObservationWindow,
            ),
        ];
        for (evidence, reason) in expected {
            assert_eq!(
                prepare_subject(case.check, &evidence, &case.key, case.provenance),
                Err(RecommendationError::Unpriced(reason))
            );
        }
    }
    Ok(())
}

#[test]
fn active_or_excluded_subjects_never_become_savings() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let active = OtherEvidence {
            observed_signal: Some(1),
            ..case.evidence
        };
        assert_eq!(
            prepare_subject(case.check, &active, &case.key, case.provenance),
            Err(RecommendationError::NotIdle(1))
        );
        for exclusion in [Exclusion::Protection, Exclusion::Retention] {
            let excluded = OtherEvidence {
                exclusion: Some(exclusion),
                ..case.evidence
            };
            assert_eq!(
                prepare_subject(case.check, &excluded, &case.key, case.provenance),
                Err(RecommendationError::Excluded(exclusion))
            );
        }
    }
    Ok(())
}

#[test]
fn batch_keeps_unpriced_and_adverse_states_explicit() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let prepared = batch_recommendation_inputs(
            case.check,
            &[
                (case.evidence, case.key.clone(), case.provenance),
                (case.evidence, case.key.clone(), case.provenance),
            ],
        )?;
        assert_eq!(prepared.len(), 1);
        assert_eq!(
            prepared[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
        let adverse = OtherEvidence {
            dependency_scope: None,
            ..case.evidence
        };
        assert_eq!(
            batch_recommendation_inputs(
                case.check,
                &[(adverse, case.key.clone(), case.provenance)],
            ),
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingDependencyScope
            ))
        );
        let recovered =
            batch_recommendation_inputs(case.check, &[(case.evidence, case.key, case.provenance)])?;
        assert_eq!(recovered.len(), 1);
        assert_eq!(
            recovered[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
        );
    }
    Ok(())
}
