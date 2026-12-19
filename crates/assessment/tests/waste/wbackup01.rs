//! Behavior tests for waste slice wbackup01: `backup.old_manual_db_snapshot`
//! and `backup.unreferenced_ebs_snapshot`.
//!
//! Each check gets its independent positive (P), near-miss (N) and
//! insufficient-evidence (I) vectors from the frozen contract, plus the exact
//! threshold boundary, duplicate-evidence isolation, protection exclusion and
//! the consuming-boundary stale-state check.

use inventory_assessment::waste::wbackup01::{
    CheckId, Disposition, EconomicEffect, EvidenceSummary, FindingClass, FindingReason,
    MissingField, NoEconomicClaimReason, NoFindingReason, NotAssessedReason, OLD_SNAPSHOT_AGE_DAYS,
    Observed, PredicateObserved, ProtectionState, Remediation, ResourceKind, Wbackup01Evidence,
    classify, classify_old_manual, classify_unreferenced_ebs, evaluate_pack, evaluate_wbackup01,
};

const RDS_ARN: &str = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T1";
const EBS_ARN: &str = "arn:aws:ec2:us-east-1:111122223333:snapshot/snap-T2";

fn rds_evidence(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> Wbackup01Evidence {
    Wbackup01Evidence {
        kind: ResourceKind::RdsDbSnapshot,
        snapshot_id: RDS_ARN.to_string(),
        created_at_epoch_day: created,
        window_end_epoch_day: window_end,
        manual,
        protection,
        size_bytes: Observed::Missing,
        scope_complete: Observed::Known(false),
        ami_referenced: Observed::Known(false),
        volume_referenced: Observed::Known(false),
    }
}

fn ebs_evidence(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
) -> Wbackup01Evidence {
    Wbackup01Evidence {
        kind: ResourceKind::EbsSnapshot,
        snapshot_id: EBS_ARN.to_string(),
        created_at_epoch_day: created,
        window_end_epoch_day: window_end,
        manual: Observed::Missing,
        protection: Observed::Missing,
        size_bytes: Observed::Known(10_737_418_240),
        scope_complete,
        ami_referenced,
        volume_referenced,
    }
}

fn old_manual_p_evidence() -> Wbackup01Evidence {
    rds_evidence(
        Observed::Known(0),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    )
}

fn ebs_p_evidence() -> Wbackup01Evidence {
    ebs_evidence(
        Observed::Known(0),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    )
}

fn hygiene_only() -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
}

fn no_verified_opportunity() -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
}

#[test]
fn old_manual_positive_isolated_finding_with_hygiene_effect() {
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    assert_eq!(result.id, CheckId::OldManualDbSnapshot);
    assert_eq!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::OldManualDbSnapshot,
        }
    );
    assert_eq!(
        result.evidence,
        EvidenceSummary {
            snapshot_id: RDS_ARN.to_string(),
            age_days: Some(OLD_SNAPSHOT_AGE_DAYS),
            size_bytes: None,
        }
    );
    assert_eq!(result.economic_effect, hygiene_only());
    assert_eq!(
        result.remediation,
        Some(Remediation::OwnerReviewExpiryAndRetention)
    );
}

#[test]
fn ebs_positive_isolated_finding_with_hygiene_effect() {
    let result = evaluate_wbackup01(&ebs_p_evidence());
    assert_eq!(result.id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::UnreferencedEbsSnapshot,
        }
    );
    assert_eq!(
        result.evidence,
        EvidenceSummary {
            snapshot_id: EBS_ARN.to_string(),
            age_days: Some(OLD_SNAPSHOT_AGE_DAYS),
            size_bytes: Some(10_737_418_240),
        }
    );
    assert_eq!(result.economic_effect, hygiene_only());
    assert_eq!(
        result.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );
}

#[test]
fn old_manual_near_miss_age_90_is_not_a_finding() {
    let ev = rds_evidence(
        Observed::Known(1),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(result.id, CheckId::OldManualDbSnapshot);
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AgeDays(OLD_SNAPSHOT_AGE_DAYS - 1),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(OLD_SNAPSHOT_AGE_DAYS),
        })
    );
    assert_eq!(result.economic_effect, no_verified_opportunity());
    assert_eq!(result.remediation, None);
}

#[test]
fn old_manual_automated_snapshot_fails_manual_predicate() {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::Automated,
            threshold_or_counterexample: PredicateObserved::Manual,
        })
    );
    assert_eq!(result.economic_effect, no_verified_opportunity());
}

#[test]
fn old_manual_missing_creation_time_is_not_assessed() {
    let ev = rds_evidence(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    assert_eq!(result.economic_effect, no_verified_opportunity());
    assert_eq!(result.remediation, None);
    assert_eq!(result.evidence.age_days, None);
}

#[test]
fn old_manual_partial_creation_time_is_not_assessed() {
    let ev = rds_evidence(
        Observed::Partial,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
}

#[test]
fn old_manual_missing_window_is_not_assessed() {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Missing,
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ObservationWindowEnd
        ))
    );
}

#[test]
fn old_manual_missing_protection_state_is_not_assessed() {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Missing,
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ProtectionState
        ))
    );
}

#[test]
fn old_manual_missing_manual_flag_is_not_assessed() {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Missing,
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::ManualFlag))
    );
}

#[test]
fn old_manual_protected_snapshot_is_exclusion_without_guidance() {
    for state in [
        ProtectionState::LegalHold,
        ProtectionState::VaultLock,
        ProtectionState::RetainedPolicy,
    ] {
        let ev = rds_evidence(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(state),
        );
        let result = evaluate_wbackup01(&ev);
        assert_eq!(
            result.disposition,
            Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            }
        );
        assert_eq!(result.remediation, None);
        assert_eq!(result.economic_effect, no_verified_opportunity());
    }
}

#[test]
fn ebs_near_miss_ami_reference_is_not_a_finding() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(true),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(result.id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AmIReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        })
    );
    assert_eq!(result.economic_effect, no_verified_opportunity());
    assert_eq!(result.remediation, None);
}

#[test]
fn ebs_near_miss_volume_reference_is_not_a_finding() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(true),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::VolumeReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        })
    );
}

#[test]
fn ebs_incomplete_scope_is_not_assessed_with_coverage_reason() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages",
            window_end_epoch_day: 120,
        })
    );
    assert_eq!(result.economic_effect, no_verified_opportunity());
}

#[test]
fn ebs_partial_scope_is_not_assessed() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Partial,
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::DependencyScope
        ))
    );
}

#[test]
fn ebs_missing_ami_inventory_is_not_assessed() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Missing,
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::AmIReferences
        ))
    );
}

#[test]
fn ebs_missing_volume_references_is_not_assessed() {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Partial,
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::VolumeReferences
        ))
    );
}

#[test]
fn ebs_missing_creation_time_is_not_assessed() {
    let ev = ebs_evidence(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
}

#[test]
fn threshold_is_exact_on_both_sides() {
    assert_eq!(
        classify_old_manual(
            Observed::Known(0),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
        super_check_outcome_waste(OLD_SNAPSHOT_AGE_DAYS)
    );
    assert_eq!(
        classify_old_manual(
            Observed::Known(1),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
        inventory_assessment::waste::wbackup01::CoreOutcome::BelowAgeThreshold {
            observed_age_days: OLD_SNAPSHOT_AGE_DAYS - 1
        }
    );
    assert_eq!(
        classify_unreferenced_ebs(
            Observed::Known(0),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        ),
        super_check_outcome_waste(OLD_SNAPSHOT_AGE_DAYS)
    );
    assert_eq!(
        classify_unreferenced_ebs(
            Observed::Known(1),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        ),
        inventory_assessment::waste::wbackup01::CoreOutcome::BelowAgeThreshold {
            observed_age_days: OLD_SNAPSHOT_AGE_DAYS - 1
        }
    );
}

fn super_check_outcome_waste(age: i64) -> inventory_assessment::waste::wbackup01::CoreOutcome {
    inventory_assessment::waste::wbackup01::CoreOutcome::Waste { age_days: age }
}

#[test]
fn created_after_window_end_is_invalid_observation() {
    let ev = rds_evidence(
        Observed::Known(100),
        Observed::Known(90),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
            created_at_epoch_day: 100,
            window_end_epoch_day: 90,
        })
    );
    assert_eq!(result.evidence.age_days, None);
}

#[test]
fn kind_isolation_one_id_per_subject() {
    let rds = old_manual_p_evidence();
    let ebs = ebs_p_evidence();
    assert_eq!(evaluate_wbackup01(&rds).id, CheckId::OldManualDbSnapshot);
    assert_eq!(
        evaluate_wbackup01(&ebs).id,
        CheckId::UnreferencedEbsSnapshot
    );

    let wrong = classify(CheckId::UnreferencedEbsSnapshot, &rds);
    assert_eq!(wrong.id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(
        wrong.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    let wrong2 = classify(CheckId::OldManualDbSnapshot, &ebs);
    assert_eq!(
        wrong2.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
}

#[test]
fn duplicate_evidence_is_one_item_per_subject_and_id() {
    let p1 = old_manual_p_evidence();
    let p2 = old_manual_p_evidence();
    let pack = evaluate_pack(&[p1, p2]);
    assert_eq!(pack.len(), 1);
    assert_eq!(pack[0].id, CheckId::OldManualDbSnapshot);
    assert_eq!(pack[0].evidence.snapshot_id, RDS_ARN);

    let mut other = old_manual_p_evidence();
    other.snapshot_id = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T9".to_string();
    let pack2 = evaluate_pack(&[old_manual_p_evidence(), other]);
    assert_eq!(pack2.len(), 2);
    let ebs_pack = evaluate_pack(&[ebs_p_evidence(), old_manual_p_evidence()]);
    assert_eq!(ebs_pack.len(), 2);
    assert_eq!(ebs_pack[0].id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(ebs_pack[1].id, CheckId::OldManualDbSnapshot);
}

#[test]
fn valid_case_followed_by_rejected_case_has_no_stale_publication() {
    let valid = old_manual_p_evidence();
    let mut rejected = rds_evidence(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    rejected.snapshot_id = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T2".to_string();
    let pack = evaluate_pack(&[valid, rejected]);
    assert_eq!(pack.len(), 2);
    assert_eq!(
        pack[0].disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::OldManualDbSnapshot,
        }
    );
    assert_eq!(pack[0].economic_effect, hygiene_only());
    assert_eq!(
        pack[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    assert_eq!(pack[1].economic_effect, no_verified_opportunity());
    assert_eq!(pack[1].remediation, None);
    for result in &pack {
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(match result.disposition {
                Disposition::Finding {
                    class: FindingClass::Waste,
                    ..
                } => NoEconomicClaimReason::HygieneOnly,
                _ => NoEconomicClaimReason::NoVerifiedOpportunity,
            })
        );
    }
}

#[test]
fn check_id_literals_are_exact_registered_ids() {
    assert_eq!(
        CheckId::OldManualDbSnapshot.as_str(),
        "backup.old_manual_db_snapshot"
    );
    assert_eq!(
        CheckId::UnreferencedEbsSnapshot.as_str(),
        "backup.unreferenced_ebs_snapshot"
    );
}
