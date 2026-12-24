//! Kani harnesses for wbackup01: exact threshold either side, duplicate
//! evidence isolation, protection blocks cleanup guidance, and missing
//! creation time never becomes a finding.

use super::{
    CheckId, CoreOutcome, EconomicEffect, FindingClass, NoEconomicClaimReason, Observed,
    ProtectionState, Remediation, Wbackup01Evidence, classify, classify_old_manual,
    classify_unreferenced_ebs, evaluate_pack,
};

fn rds_evidence(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> Wbackup01Evidence {
    Wbackup01Evidence {
        kind: super::ResourceKind::RdsDbSnapshot,
        snapshot_id: "arn:aws:rds:us-east-1:111122223333:db-snapshot:kani".to_string(),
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
        kind: super::ResourceKind::EbsSnapshot,
        snapshot_id: "arn:aws:ec2:us-east-1:111122223333:snapshot/kani".to_string(),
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

/// The old-manual threshold is exact on both sides for every timestamp pair:
/// with a known manual, unprotected snapshot, Waste iff age >= 91 and
/// BelowAgeThreshold iff age < 91; out-of-range ages are invalid observations.
#[kani::proof]
#[kani::unwind(8)]
fn old_manual_threshold_is_exact_either_side() {
    let created: i64 = kani::any();
    let window_end: i64 = kani::any();
    let outcome = classify_old_manual(
        Observed::Known(created),
        Observed::Known(window_end),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let age = window_end as i128 - created as i128;
    kani::cover!(age == 90, "old manual age just below threshold");
    kani::cover!(age == 91, "old manual age at threshold");
    if age < 0 || age > i64::MAX as i128 {
        assert!(matches!(
            outcome,
            CoreOutcome::InvalidObservation {
                created_at_epoch_day: _,
                window_end_epoch_day: _
            }
        ));
    } else {
        match outcome {
            CoreOutcome::Waste { age_days } => {
                assert_eq!(age_days as i128, age);
                assert!(age >= 91);
            }
            CoreOutcome::BelowAgeThreshold { observed_age_days } => {
                assert_eq!(observed_age_days as i128, age);
                assert!(age < 91);
            }
            _ => unreachable!(),
        }
    }
}

/// The EBS unreferenced threshold is exact on both sides for every timestamp
/// pair with a complete scope and no references.
#[kani::proof]
#[kani::unwind(8)]
fn ebs_threshold_is_exact_either_side() {
    let created: i64 = kani::any();
    let window_end: i64 = kani::any();
    let outcome = classify_unreferenced_ebs(
        Observed::Known(created),
        Observed::Known(window_end),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    );
    let age = window_end as i128 - created as i128;
    kani::cover!(age == 90, "EBS age just below threshold");
    kani::cover!(age == 91, "EBS age at threshold");
    if age < 0 || age > i64::MAX as i128 {
        assert!(matches!(
            outcome,
            CoreOutcome::InvalidObservation {
                created_at_epoch_day: _,
                window_end_epoch_day: _
            }
        ));
    } else {
        match outcome {
            CoreOutcome::Waste { age_days } => {
                assert_eq!(age_days as i128, age);
                assert!(age >= 91);
            }
            CoreOutcome::BelowAgeThreshold { observed_age_days } => {
                assert_eq!(observed_age_days as i128, age);
                assert!(age < 91);
            }
            _ => unreachable!(),
        }
    }
}

/// Boundary exactness on concrete values: age exactly 91 flags, age 90 does
/// not, for both checks.
#[kani::proof]
#[kani::unwind(8)]
fn boundary_flags_at_and_just_below_threshold() {
    let at = classify_old_manual(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert!(matches!(at, CoreOutcome::Waste { age_days: 91 }));

    let below = classify_old_manual(
        Observed::Known(1),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert!(matches!(
        below,
        CoreOutcome::BelowAgeThreshold {
            observed_age_days: 90
        }
    ));

    let ebs_at = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    );
    assert!(matches!(ebs_at, CoreOutcome::Waste { age_days: 91 }));
}

/// Duplicate evidence yields one pack item per (check ID, snapshot ARN):
/// evaluating the same subject twice publishes it once, and two subjects of
/// the same check publish twice.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_one_item_per_subject_and_id() {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let pack = evaluate_pack(&[ev.clone(), ev.clone()]);
    assert_eq!(pack.len(), 1);
    assert_eq!(pack[0].id, CheckId::OldManualDbSnapshot);

    let mut other = ev.clone();
    other.snapshot_id = "arn:aws:rds:us-east-1:111122223333:db-snapshot:kani-2".to_string();
    let pack2 = evaluate_pack(&[ev, other]);
    assert_eq!(pack2.len(), 2);
}

/// A protected snapshot is an exclusion finding with no cleanup guidance, and
/// never a waste finding with remediation attached.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_cleanup_guidance() {
    let result = classify(
        CheckId::OldManualDbSnapshot,
        &rds_evidence(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::LegalHold),
        ),
    );
    match result.disposition {
        super::Disposition::Finding { class, reason } => {
            assert_eq!(class, FindingClass::Exclusion);
            assert_eq!(reason, super::FindingReason::ProtectedResource);
        }
        _ => unreachable!(),
    }
    assert!(result.remediation.is_none());
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let unprotected = classify(
        CheckId::OldManualDbSnapshot,
        &rds_evidence(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
    );
    assert_eq!(
        unprotected.remediation,
        Some(Remediation::OwnerReviewExpiryAndRetention)
    );
}

/// Every protected lifecycle state, including retained policy and vault lock,
/// is excluded regardless of age and cannot produce cleanup guidance.
#[kani::proof]
#[kani::unwind(8)]
fn all_retention_states_block_cleanup_guidance() {
    let protection: ProtectionState = kani::any();
    let result = classify(
        CheckId::OldManualDbSnapshot,
        &rds_evidence(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(protection),
        ),
    );
    match protection {
        ProtectionState::Unprotected => {
            assert!(matches!(
                result.disposition,
                super::Disposition::Finding {
                    class: FindingClass::Waste,
                    ..
                }
            ));
            assert_eq!(
                result.remediation,
                Some(Remediation::OwnerReviewExpiryAndRetention)
            );
        }
        ProtectionState::LegalHold
        | ProtectionState::VaultLock
        | ProtectionState::RetainedPolicy => {
            assert!(matches!(
                result.disposition,
                super::Disposition::Finding {
                    class: FindingClass::Exclusion,
                    ..
                }
            ));
            assert_eq!(result.remediation, None);
            assert_eq!(
                result.economic_effect,
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity,)
            );
            kani::cover!(protection == ProtectionState::RetainedPolicy);
            kani::cover!(protection == ProtectionState::VaultLock);
            kani::cover!(protection == ProtectionState::LegalHold);
        }
    }
}

/// Conflicting duplicates of the same subject fail closed in either input
/// order, even when one observation alone would otherwise be a waste finding.
#[kani::proof]
#[kani::unwind(8)]
fn conflicting_duplicates_are_unknown_in_either_order() {
    let first = rds_evidence(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let mut conflicting = first.clone();
    conflicting.created_at_epoch_day = Observed::Missing;

    let forward = evaluate_pack(&[first.clone(), conflicting.clone()]);
    let reverse = evaluate_pack(&[conflicting, first]);
    assert_eq!(forward.len(), 1);
    assert_eq!(reverse.len(), 1);
    assert_eq!(forward[0].id, CheckId::OldManualDbSnapshot);
    assert_eq!(reverse[0].id, CheckId::OldManualDbSnapshot);
    assert_eq!(forward[0].disposition, reverse[0].disposition);
    assert!(matches!(
        forward[0].disposition,
        super::Disposition::NotAssessed(super::NotAssessedReason::ConflictingEvidence)
    ));
    assert_eq!(forward[0].remediation, None);
    assert_eq!(reverse[0].remediation, None);
    assert_eq!(
        forward[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity,)
    );
    assert_eq!(
        reverse[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity,)
    );
}

/// Removing the snapshot creation time yields NotAssessed, never a finding
/// and never a zero-cost claim.
#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_and_dependency_scope_are_not_assessed() {
    let missing_window = classify(
        CheckId::OldManualDbSnapshot,
        &rds_evidence(
            Observed::Known(0),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
    );
    assert_eq!(
        missing_window.disposition,
        super::Disposition::NotAssessed(super::NotAssessedReason::MissingEvidence(
            super::MissingField::ObservationWindowEnd,
        )),
    );
    assert_eq!(missing_window.remediation, None);
    assert_eq!(
        missing_window.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity,)
    );

    let missing_scope = classify(
        CheckId::UnreferencedEbsSnapshot,
        &ebs_evidence(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Missing,
            Observed::Known(false),
            Observed::Known(false),
        ),
    );
    assert_eq!(
        missing_scope.disposition,
        super::Disposition::NotAssessed(super::NotAssessedReason::MissingEvidence(
            super::MissingField::DependencyScope,
        )),
    );
    assert_eq!(missing_scope.remediation, None);
    assert_eq!(
        missing_scope.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity,)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_creation_time_is_not_assessed() {
    let result = classify(
        CheckId::OldManualDbSnapshot,
        &rds_evidence(
            Observed::Missing,
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
    );
    match result.disposition {
        super::Disposition::NotAssessed(super::NotAssessedReason::MissingEvidence(
            super::MissingField::SnapshotCreatedAt,
        )) => {}
        _ => unreachable!(),
    }
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}
