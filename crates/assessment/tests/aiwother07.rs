//! Production consumer test: pure wother07 classifications flow through the
//! real bridge and the existing `report::csv::savings` projection.
//!
//! valid → a priced MemoryDB subject binds to a real finding (stable rule id,
//! subject key from the inventory path, caller-supplied source provenance,
//! period = the proven lookback) and encodes a real CSV amount.
//! rejected → an unassessed subject (unresolved cost) and a consent-absent
//! export are rejected / blank, never silently zero; a mismatched inventory
//! kind is refused before any finding is built.
//! recovered → with the cost resolved and consent restored, the same subject
//! re-encodes the same priced row; the discarded attempt leaves no amount.

use std::error::Error;

use inventory_assessment::evidence::fact::{AmountBasis, EvidenceReference};
use inventory_assessment::evidence::view::AssessmentView;
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wother07::{
    CheckId, DependencyStatus, EvidenceProvenanceInput, Exclusion, NotAssessedReason,
    OtherEvidence, PreparedSubject, RecommendationError, ResourceKind, assessment_view,
    batch_recommendation_inputs, prepare_subject, recommendation_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const ACCOUNT: &str = "123456789012";

fn memorydb_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::MemoryDB::Cluster")?,
        id: ResourceId::parse("memorydb-cluster-idle0")?,
    })
}

fn provenance(source: &'static [u8], observed_at_ms: u64) -> EvidenceProvenanceInput<'static> {
    EvidenceProvenanceInput {
        source,
        reference: EvidenceReference::from_bytes([7; 32]),
        observed_at_ms,
        confidence_permille: 1000,
    }
}

fn memorydb_evidence(signal: i128, days: i128, cost: Option<i128>) -> OtherEvidence {
    OtherEvidence {
        subject_id: 7_001,
        region_id: 1,
        kind: ResourceKind::MemoryDbCluster,
        observed_signal: Some(signal),
        lookback_days: Some(days),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

fn route53_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        kind: Kind::parse("AWS::Route53::HealthCheck")?,
        id: ResourceId::parse("healthcheck-unused")?,
        ..memorydb_key()?
    })
}

fn route53_evidence(signal: i128, days: i128, cost: Option<i128>) -> OtherEvidence {
    OtherEvidence {
        subject_id: 9_002,
        region_id: 1,
        kind: ResourceKind::Route53HealthCheck,
        observed_signal: Some(signal),
        lookback_days: Some(days),
        dependency_scope: Some(DependencyStatus::Complete),
        monthly_cost_cents: cost,
        exclusion: None,
    }
}

fn safe_report_with_consent<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

fn prepared_priced(key: &ResourceKey) -> Result<PreparedSubject, Box<dyn Error>> {
    let evidence = memorydb_evidence(0, 14, Some(4_000));
    Ok(prepare_subject(
        CheckId::IdleMemoryDbCluster,
        &evidence,
        key,
        provenance(b"memorydb://DescribeClusters", 1_735_689_600_000),
    )?)
}

fn encode_prepared(subject: &PreparedSubject) -> Result<String, Box<dyn Error>> {
    let view = assessment_view(subject)?;
    let recommendation = recommendation_input(&view, subject, "USD")?;
    let safe = safe_report_with_consent(&view, true)?;
    Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
}

struct PublicCase {
    check: CheckId,
    key: ResourceKey,
    evidence: OtherEvidence,
    source: &'static [u8],
    amount: &'static str,
    threshold: i128,
    threshold_amount: &'static str,
    above_amount: &'static str,
    expected_micros: u64,
}

fn deployed_cases() -> Result<[PublicCase; 2], Box<dyn Error>> {
    Ok([
        PublicCase {
            check: CheckId::IdleMemoryDbCluster,
            key: memorydb_key()?,
            evidence: memorydb_evidence(0, 14, Some(4_000)),
            source: b"memorydb://DescribeClusters",
            amount: "40.00",
            threshold: 100,
            threshold_amount: "1.00",
            above_amount: "1.01",
            expected_micros: 40_000_000,
        },
        PublicCase {
            check: CheckId::UnusedRoute53HealthCheck,
            key: route53_key()?,
            evidence: route53_evidence(0, 7, Some(50)),
            source: b"route53://ListHealthChecks",
            amount: "0.50",
            threshold: 50,
            threshold_amount: "0.50",
            above_amount: "0.51",
            expected_micros: 500_000,
        },
    ])
}

fn case_provenance(case: &PublicCase) -> EvidenceProvenanceInput<'static> {
    provenance(case.source, 1_735_689_600_000)
}

fn encode_case(case: &PublicCase, evidence: OtherEvidence) -> Result<String, Box<dyn Error>> {
    let subject = prepare_subject(case.check, &evidence, &case.key, case_provenance(case))?;
    encode_prepared(&subject)
}

fn expected_csv(amount: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}{ACCOUNT},{amount},USD,monthly,known\r\n")
}
fn expected_empty_csv() -> String {
    format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
}

#[test]
fn valid_priced_subject_encodes_real_savings_csv() -> Result<(), Box<dyn Error>> {
    let key = memorydb_key()?;
    let subject = prepared_priced(&key)?;
    assert_eq!(
        subject.finding.rule_id(),
        CheckId::IdleMemoryDbCluster.as_str().as_bytes()
    );
    assert_eq!(subject.amount.as_str(), "40.00");
    assert_eq!(subject.finding.subject_key(), b"aws/123456789012/us-east-1/AWS::MemoryDB::Cluster/memorydb-cluster-idle0");
    assert_eq!(
        subject.finding.selected_provenance().source(),
        b"memorydb://DescribeClusters"
    );
    assert_eq!(
        subject.finding.selected_provenance().observation().observed_at_ms(),
        1_735_689_600_000
    );
    assert_eq!(subject.finding.period(), 14);
    let view = assessment_view(&subject)?;
    let recommendation = recommendation_input(&view, &subject, "USD")?;
    assert_eq!(
        recommendation.evidence_period(),
        subject.finding.period()
    );
    let safe = safe_report_with_consent(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{ACCOUNT},40.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn unresolvable_cost_is_rejected_and_leaves_no_amount() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let evidence = OtherEvidence {
            monthly_cost_cents: None,
            ..case.evidence
        };
        assert_eq!(
            prepare_subject(case.check, &evidence, &case.key, case_provenance(&case)),
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingCost
            ))
        );
    }
    Ok(())
}

#[test]
fn known_below_threshold_cost_is_rejected_without_becoming_missing_cost() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let below = OtherEvidence {
            monthly_cost_cents: Some(case.threshold - 1),
            ..case.evidence
        };
        assert_eq!(
            prepare_subject(case.check, &below, &case.key, case_provenance(&case)),
            Err(RecommendationError::BelowThreshold)
        );
        assert_eq!(encode_case(&case, case.evidence)?, expected_csv(case.amount));
    }
    Ok(())
}

#[test]
fn mismatched_inventory_kind_is_rejected_before_binding() -> Result<(), Box<dyn Error>> {
    let key = ResourceKey {
        kind: Kind::parse("AWS::Route53::HealthCheck")?,
        ..memorydb_key()?
    };
    let evidence = memorydb_evidence(0, 14, Some(4_000));
    let outcome = prepare_subject(
        CheckId::IdleMemoryDbCluster,
        &evidence,
        &key,
        provenance(b"memorydb://DescribeClusters", 1_735_689_600_000),
    );
    assert_eq!(
        outcome,
        Err(RecommendationError::InventoryKindMismatch {
            actual: "AWS::Route53::HealthCheck"
        })
    );
    Ok(())
}

#[test]
fn excluded_and_active_subjects_never_bind() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let expected = expected_csv(case.amount);
        for exclusion in [Exclusion::Protection, Exclusion::Retention] {
            assert_eq!(encode_case(&case, case.evidence)?, expected);
            let excluded = OtherEvidence {
                exclusion: Some(exclusion),
                ..case.evidence
            };
            assert_eq!(
                prepare_subject(case.check, &excluded, &case.key, case_provenance(&case)),
                Err(RecommendationError::Excluded(exclusion))
            );
            assert_eq!(encode_case(&case, case.evidence)?, expected);
        }

        assert_eq!(encode_case(&case, case.evidence)?, expected);
        let active = OtherEvidence {
            observed_signal: Some(1),
            ..case.evidence
        };
        assert_eq!(
            prepare_subject(case.check, &active, &case.key, case_provenance(&case)),
            Err(RecommendationError::NotIdle(1))
        );
        assert_eq!(encode_case(&case, case.evidence)?, expected);
    }
    Ok(())
}

#[test]
fn public_threshold_duplicates_and_hygiene_gate_for_each_id() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let at_threshold = OtherEvidence {
            monthly_cost_cents: Some(case.threshold),
            ..case.evidence
        };
        let source = case_provenance(&case);
        let duplicates = batch_recommendation_inputs(
            case.check,
            &[
                (at_threshold, case.key.clone(), source),
                (at_threshold, case.key.clone(), source),
            ],
        )?;
        assert_eq!(duplicates.len(), 1);
        let subject = duplicates.first().ok_or("missing prepared subject")?;
        assert_eq!(subject.finding.rule_id(), case.check.as_str().as_bytes());
        let expected = expected_csv(case.threshold_amount);
        assert_eq!(encode_prepared(subject)?, expected);

        let above = OtherEvidence {
            monthly_cost_cents: Some(case.threshold + 1),
            ..case.evidence
        };
        assert_eq!(encode_case(&case, above)?, expected_csv(case.above_amount));

        let below = OtherEvidence {
            monthly_cost_cents: Some(case.threshold - 1),
            ..case.evidence
        };
        assert_eq!(encode_case(&case, at_threshold)?, expected);
        assert_eq!(
            prepare_subject(case.check, &below, &case.key, source),
            Err(RecommendationError::BelowThreshold)
        );
        assert_eq!(encode_case(&case, at_threshold)?, expected);
    }
    Ok(())
}

#[test]
fn rejected_attempt_recovered_with_resolved_cost_and_consent() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let expected = expected_csv(case.amount);
        let adverse = [
            (
                OtherEvidence {
                    monthly_cost_cents: None,
                    ..case.evidence
                },
                RecommendationError::Unpriced(NotAssessedReason::MissingCost),
            ),
            (
                OtherEvidence {
                    observed_signal: None,
                    ..case.evidence
                },
                RecommendationError::Unpriced(NotAssessedReason::MissingSignal),
            ),
            (
                OtherEvidence {
                    lookback_days: None,
                    ..case.evidence
                },
                RecommendationError::Unpriced(NotAssessedReason::MissingObservation),
            ),
            (
                OtherEvidence {
                    dependency_scope: None,
                    ..case.evidence
                },
                RecommendationError::Unpriced(NotAssessedReason::MissingDependencyScope),
            ),
        ];
        for (evidence, expected_error) in adverse {
            assert_eq!(encode_case(&case, case.evidence)?, expected);
            assert_eq!(
                prepare_subject(case.check, &evidence, &case.key, case_provenance(&case)),
                Err(expected_error)
            );
            assert_eq!(encode_case(&case, case.evidence)?, expected);
        }

        let subject = prepare_subject(
            case.check,
            &case.evidence,
            &case.key,
            case_provenance(&case),
        )?;
        assert_eq!(
            subject.finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: case.expected_micros,
            }
        );
        let view = assessment_view(&subject)?;
        let recommendation = recommendation_input(&view, &subject, "USD")?;
        let safe = safe_report_with_consent(&view, true)?;
        assert_eq!(encode_savings_csv(&view, &safe, &[recommendation])?, expected);

        let unconsented = safe_report_with_consent(&view, false)?;
        let blocked = encode_savings_csv(&view, &unconsented, &[recommendation])?;
        assert_eq!(
            blocked,
            format!(
                "{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
            )
        );
        assert!(!blocked.contains(",0,"));
    }
    Ok(())
}

#[test]
fn usd_cost_cannot_be_relabelled_and_recovers_for_each_id() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let subject = prepare_subject(
            case.check,
            &case.evidence,
            &case.key,
            case_provenance(&case),
        )?;
        assert_eq!(
            subject.finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: case.expected_micros,
            }
        );
        let view = assessment_view(&subject)?;
        let adverse = recommendation_input(&view, &subject, "EUR");
        assert_eq!(adverse, Err(RecommendationError::CurrencyMismatch));
        let recovered = recommendation_input(&view, &subject, "USD")?;
        let safe = safe_report_with_consent(&view, true)?;
        assert_eq!(
            encode_savings_csv(&view, &safe, &[recovered])?,
            expected_csv(case.amount)
        );
    }
    Ok(())
}

#[test]
fn route53_priced_subject_encodes_real_savings_csv() -> Result<(), Box<dyn Error>> {
    let key = route53_key()?;
    let evidence = route53_evidence(0, 7, Some(50));
    let subject = prepare_subject(
        CheckId::UnusedRoute53HealthCheck,
        &evidence,
        &key,
        provenance(b"route53://ListHealthChecks", 1_735_689_600_000),
    )?;
    assert_eq!(subject.amount.as_str(), "0.50");
    assert_eq!(
        subject.finding.rule_id(),
        CheckId::UnusedRoute53HealthCheck.as_str().as_bytes()
    );
    assert_eq!(
        subject.finding.selected_provenance().source(),
        b"route53://ListHealthChecks"
    );
    assert_eq!(subject.finding.period(), 7);
    let view = assessment_view(&subject)?;
    let recommendation = recommendation_input(&view, &subject, "USD")?;
    let safe = safe_report_with_consent(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{ACCOUNT},0.50,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn external_batch_deduplicates_rejects_conflicts_and_recovers() -> Result<(), Box<dyn Error>> {
    for case in deployed_cases()? {
        let source = case_provenance(&case);
        let expected = expected_csv(case.amount);
        let duplicates = batch_recommendation_inputs(
            case.check,
            &[
                (case.evidence, case.key.clone(), source),
                (case.evidence, case.key.clone(), source),
            ],
        )?;
        assert_eq!(duplicates.len(), 1);
        let subject = duplicates.first().ok_or("missing prepared subject")?;
        assert_eq!(encode_prepared(subject)?, expected);

        let conflicting = OtherEvidence {
            monthly_cost_cents: Some(case.threshold + 5_000),
            ..case.evidence
        };
        let rejected = batch_recommendation_inputs(
            case.check,
            &[
                (case.evidence, case.key.clone(), source),
                (conflicting, case.key.clone(), source),
            ],
        );
        assert_eq!(rejected, Err(RecommendationError::AmbiguousBinding));

        let other_id = if case.check == CheckId::IdleMemoryDbCluster {
            "memorydb-cluster-other"
        } else {
            "healthcheck-other"
        };
        let other_key = ResourceKey {
            id: ResourceId::parse(other_id)?,
            ..case.key.clone()
        };
        let other_evidence = OtherEvidence {
            subject_id: case.evidence.subject_id + 1,
            monthly_cost_cents: None,
            ..case.evidence
        };
        let other_source = EvidenceProvenanceInput {
            reference: EvidenceReference::from_bytes([8; 32]),
            ..source
        };
        let partial = batch_recommendation_inputs(
            case.check,
            &[
                (case.evidence, case.key.clone(), source),
                (other_evidence, other_key, other_source),
            ],
        );
        assert_eq!(
            partial,
            Err(RecommendationError::Unpriced(
                NotAssessedReason::MissingCost
            ))
        );

        let recovered = batch_recommendation_inputs(
            case.check,
            &[(case.evidence, case.key.clone(), source)],
        )?;
        let subject = recovered.first().ok_or("missing recovered subject")?;
        assert_eq!(encode_prepared(subject)?, expected);
    }
    Ok(())
}

#[test]
fn external_batch_keeps_colliding_ids_in_distinct_regions() -> Result<(), Box<dyn Error>> {
    let east_key = memorydb_key()?;
    let west_key = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..east_key.clone()
    };
    let east_evidence = memorydb_evidence(0, 14, Some(4_000));
    let west_evidence = OtherEvidence {
        region_id: 2,
        ..east_evidence
    };
    let east_source = provenance(b"memorydb://DescribeClusters", 1_735_689_600_000);
    let west_source = EvidenceProvenanceInput {
        reference: EvidenceReference::from_bytes([8; 32]),
        ..east_source
    };

    let prepared = batch_recommendation_inputs(
        CheckId::IdleMemoryDbCluster,
        &[
            (east_evidence, east_key.clone(), east_source),
            (west_evidence, west_key.clone(), west_source),
        ],
    )?;
    assert_eq!(prepared.len(), 2);
    let east = prepared.first().ok_or("missing east subject")?;
    let west = prepared.get(1).ok_or("missing west subject")?;
    assert_eq!(east.key, east_key);
    assert_eq!(west.key, west_key);
    assert_ne!(east.finding.subject_key(), west.finding.subject_key());
    Ok(())
}

#[test]
fn external_batch_rejects_conflicting_key_provenance_and_evidence() -> Result<(), Box<dyn Error>> {
    let key = memorydb_key()?;
    let evidence = memorydb_evidence(0, 14, Some(4_000));
    let source = provenance(b"memorydb://DescribeClusters", 1_735_689_600_000);
    let other_source = EvidenceProvenanceInput {
        reference: EvidenceReference::from_bytes([8; 32]),
        ..source
    };
    let provenance_conflict = batch_recommendation_inputs(
        CheckId::IdleMemoryDbCluster,
        &[
            (evidence, key.clone(), source),
            (evidence, key.clone(), other_source),
        ],
    );
    assert_eq!(
        provenance_conflict,
        Err(RecommendationError::AmbiguousBinding)
    );

    let other_key = ResourceKey {
        id: ResourceId::parse("memorydb-cluster-other")?,
        ..key.clone()
    };
    let evidence_conflict = batch_recommendation_inputs(
        CheckId::IdleMemoryDbCluster,
        &[
            (evidence, key.clone(), source),
            (evidence, other_key, source),
        ],
    );
    assert_eq!(
        evidence_conflict,
        Err(RecommendationError::AmbiguousBinding)
    );

    let other_region_key = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..key.clone()
    };
    let other_region_evidence = OtherEvidence {
        region_id: 2,
        ..evidence
    };
    let provenance_reuse = batch_recommendation_inputs(
        CheckId::IdleMemoryDbCluster,
        &[
            (evidence, key, source),
            (other_region_evidence, other_region_key, source),
        ],
    );
    assert_eq!(
        provenance_reuse,
        Err(RecommendationError::AmbiguousBinding)
    );
    Ok(())
}

#[test]
fn subject_key_too_long_is_rejected() -> Result<(), Box<dyn Error>> {
    let long_id = "a".repeat(250);
    let key = ResourceKey {
        id: ResourceId::parse(&long_id)?,
        ..memorydb_key()?
    };
    let evidence = memorydb_evidence(0, 14, Some(4_000));
    assert_eq!(
        prepare_subject(
            CheckId::IdleMemoryDbCluster,
            &evidence,
            &key,
            provenance(b"memorydb://DescribeClusters", 1_735_689_600_000),
        ),
        Err(RecommendationError::SubjectKeyTooLong)
    );
    Ok(())
}
