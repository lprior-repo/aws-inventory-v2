use std::error::Error;

use proptest::prelude::*;

macro_rules! fallible_assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(::std::io::Error::other(format!(
                "assertion failed: left = {left:?}, right = {right:?}"
            ))
            .into());
        }
    }};
}

macro_rules! fallible_assert {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(::std::io::Error::other(concat!(
                "assertion failed: ",
                stringify!($condition)
            ))
            .into());
        }
    }};
}
#[path = "wbackup01_source.rs"]
mod source_mismatch;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbackup01::{
    BACKUP_POLICIES, CheckId, Disposition, EBS_SCOPE_SOURCE, EconomicEffect, EvidenceSummary,
    FindingClass, FindingReason, MissingField, NoEconomicClaimReason, NoFindingReason,
    NotAssessedReason, OLD_SNAPSHOT_AGE_DAYS, Observed, PredicateObserved, ProjectionRejection,
    ProtectionState, Remediation, ResourceKind, Wbackup01Evidence, classify, classify_old_manual,
    classify_unreferenced_ebs, evaluate_pack, evaluate_wbackup01, recommendations_for_pack,
    savings_recommendation_current_only,
};
use inventory_core::inventory::ResourceKey;

const RDS_ARN: &str = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T1";
const EBS_ARN: &str = "arn:aws:ec2:us-east-1:111122223333:snapshot/snap-T2";
const SNAPSHOT_OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SNAPSHOT_OBSERVED_AT_EPOCH_DAY: i64 = 20_089;

fn align_observation_days(
    created: Observed<i64>,
    window_end: Observed<i64>,
) -> (Observed<i64>, Observed<i64>) {
    match window_end {
        Observed::Known(known_window_end) => {
            let aligned_created = match created {
                Observed::Known(known_created) => {
                    let age = match known_window_end.checked_sub(known_created) {
                        Some(age) => age,
                        None => {
                            return (
                                Observed::Known(known_created),
                                Observed::Known(known_window_end),
                            );
                        }
                    };
                    SNAPSHOT_OBSERVED_AT_EPOCH_DAY
                        .checked_sub(age)
                        .map(Observed::Known)
                }
                Observed::Missing => Some(Observed::Missing),
                Observed::Partial => Some(Observed::Partial),
            };
            match aligned_created {
                Some(present_created) => (
                    present_created,
                    Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY),
                ),
                None => (created, Observed::Known(known_window_end)),
            }
        }
        Observed::Missing => (created, Observed::Missing),
        Observed::Partial => (created, Observed::Partial),
    }
}

fn rds_evidence(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> Wbackup01Evidence {
    let (created_at_epoch_day, window_end_epoch_day) = align_observation_days(created, window_end);
    Wbackup01Evidence {
        kind: ResourceKind::RdsDbSnapshot,
        snapshot_id: RDS_ARN.to_string(),
        evidence_source: "rds:DescribeDBSnapshots",
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        evidence_period: 30,
        observed_at_ms: SNAPSHOT_OBSERVED_AT_MS,
        created_at_epoch_day,
        window_end_epoch_day,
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
    let (created_at_epoch_day, window_end_epoch_day) = align_observation_days(created, window_end);
    Wbackup01Evidence {
        kind: ResourceKind::EbsSnapshot,
        snapshot_id: EBS_ARN.to_string(),
        evidence_source: EBS_SCOPE_SOURCE,
        evidence_reference: EvidenceReference::from_bytes([8; 32]),
        evidence_period: 30,
        observed_at_ms: SNAPSHOT_OBSERVED_AT_MS,
        created_at_epoch_day,
        window_end_epoch_day,
        manual: Observed::Missing,
        protection: Observed::Known(ProtectionState::Unprotected),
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

fn item<T>(items: &[T], index: usize) -> Result<&T, std::io::Error> {
    items
        .get(index)
        .ok_or_else(|| std::io::Error::other("missing expected test item"))
}
#[test]
fn production_dispatch_emits_each_registered_backup_id() -> Result<(), Box<dyn Error>> {
    let old_manual = evaluate_wbackup01(&old_manual_p_evidence());
    let unreferenced = evaluate_wbackup01(&ebs_p_evidence());

    fallible_assert_eq!(old_manual.id.as_str(), "backup.old_manual_db_snapshot");
    fallible_assert_eq!(unreferenced.id.as_str(), "backup.unreferenced_ebs_snapshot");
    let old_manual_policy = item(&BACKUP_POLICIES, 0)?;
    let unreferenced_policy = item(&BACKUP_POLICIES, 1)?;
    fallible_assert_eq!(old_manual_policy.id, old_manual.id);
    fallible_assert_eq!(old_manual_policy.eligible_kind, ResourceKind::RdsDbSnapshot);
    fallible_assert_eq!(old_manual_policy.source, "rds:DescribeDBSnapshots");
    fallible_assert_eq!(
        old_manual_policy.quantity_unit,
        "bytes (storage quantity only; no billing claim)"
    );
    fallible_assert_eq!(
        old_manual_policy.evidenced_signal,
        "manual=true; age from SnapshotCreateTime to observation-window end"
    );
    fallible_assert_eq!(old_manual_policy.threshold_days, OLD_SNAPSHOT_AGE_DAYS);
    fallible_assert_eq!(old_manual_policy.lookback_days, OLD_SNAPSHOT_AGE_DAYS);
    fallible_assert_eq!(
        old_manual_policy.exclusions,
        "automated snapshots; legal hold; vault lock; retained policy"
    );
    fallible_assert_eq!(
        old_manual_policy.remediation,
        Remediation::OwnerReviewExpiryAndRetention
    );
    fallible_assert_eq!(unreferenced_policy.id, unreferenced.id);
    fallible_assert_eq!(unreferenced_policy.eligible_kind, ResourceKind::EbsSnapshot);
    fallible_assert_eq!(unreferenced_policy.source, EBS_SCOPE_SOURCE);
    fallible_assert_eq!(
        unreferenced_policy.quantity_unit,
        "bytes (snapshot size; no billing claim)"
    );
    fallible_assert_eq!(
        unreferenced_policy.evidenced_signal,
        "complete same-account scope; no AMI or volume references; age from StartTime"
    );
    fallible_assert_eq!(unreferenced_policy.threshold_days, OLD_SNAPSHOT_AGE_DAYS);
    fallible_assert_eq!(unreferenced_policy.lookback_days, OLD_SNAPSHOT_AGE_DAYS);
    fallible_assert_eq!(
        unreferenced_policy.exclusions,
        "incomplete dependency scope; any AMI reference; any volume reference"
    );
    fallible_assert_eq!(
        unreferenced_policy.remediation,
        Remediation::OwnerReviewReferenceClosure
    );
    Ok(())
}

#[test]
fn old_manual_positive_isolated_finding_with_hygiene_effect() -> Result<(), Box<dyn Error>> {
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(result.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::OldManualDbSnapshot,
        }
    );
    fallible_assert_eq!(
        result.evidence,
        EvidenceSummary {
            snapshot_id: RDS_ARN.to_string(),
            age_days: Some(OLD_SNAPSHOT_AGE_DAYS),
            size_bytes: None,
        }
    );
    fallible_assert_eq!(result.economic_effect, hygiene_only());
    fallible_assert_eq!(
        result.remediation,
        Some(Remediation::OwnerReviewExpiryAndRetention)
    );
    Ok(())
}

#[test]
fn ebs_positive_isolated_finding_with_hygiene_effect() -> Result<(), Box<dyn Error>> {
    let result = evaluate_wbackup01(&ebs_p_evidence());
    fallible_assert_eq!(result.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::UnreferencedEbsSnapshot,
        }
    );
    fallible_assert_eq!(
        result.evidence,
        EvidenceSummary {
            snapshot_id: EBS_ARN.to_string(),
            age_days: Some(OLD_SNAPSHOT_AGE_DAYS),
            size_bytes: Some(10_737_418_240),
        }
    );
    fallible_assert_eq!(result.economic_effect, hygiene_only());
    fallible_assert_eq!(
        result.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );
    Ok(())
}

#[test]
fn old_manual_near_miss_age_90_is_not_a_finding() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(1),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(result.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AgeDays(OLD_SNAPSHOT_AGE_DAYS - 1),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(OLD_SNAPSHOT_AGE_DAYS),
        })
    );
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);
    Ok(())
}

#[test]
fn old_manual_automated_snapshot_fails_manual_predicate() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::Automated,
            threshold_or_counterexample: PredicateObserved::Manual,
        })
    );
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    Ok(())
}

#[test]
fn old_manual_missing_creation_time_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Missing,
        Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);
    fallible_assert_eq!(result.evidence.age_days, None);
    Ok(())
}

#[test]
fn old_manual_partial_creation_time_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Partial,
        Observed::Known(0),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    Ok(())
}

#[test]
fn old_manual_missing_window_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Missing,
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ObservationWindowEnd
        ))
    );
    Ok(())
}

#[test]
fn old_manual_missing_protection_state_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Missing,
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ProtectionState
        ))
    );
    Ok(())
}

#[test]
fn old_manual_missing_manual_flag_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Missing,
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::ManualFlag))
    );
    Ok(())
}

#[test]
fn old_manual_protected_snapshot_is_exclusion_without_guidance() -> Result<(), Box<dyn Error>> {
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
        fallible_assert_eq!(
            result.disposition,
            Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            }
        );
        fallible_assert_eq!(result.remediation, None);
        fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    }
    Ok(())
}

#[test]
fn ebs_near_miss_ami_reference_is_not_a_finding() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(true),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(result.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AmIReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        })
    );
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);
    Ok(())
}

#[test]
fn ebs_near_miss_volume_reference_is_not_a_finding() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(true),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::VolumeReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        })
    );
    Ok(())
}

#[test]
fn ebs_incomplete_scope_is_not_assessed_with_coverage_reason() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages",
            window_end_epoch_day: SNAPSHOT_OBSERVED_AT_EPOCH_DAY,
        })
    );
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    Ok(())
}

#[test]
fn ebs_partial_scope_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Partial,
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::DependencyScope
        ))
    );
    Ok(())
}

#[test]
fn ebs_missing_ami_inventory_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Missing,
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::AmIReferences
        ))
    );
    Ok(())
}

#[test]
fn ebs_missing_volume_references_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Partial,
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::VolumeReferences
        ))
    );
    Ok(())
}

#[test]
fn ebs_protection_must_be_known_and_unprotected_for_guidance() -> Result<(), Box<dyn Error>> {
    let mut ev = ebs_p_evidence();
    let valid = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        valid.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::UnreferencedEbsSnapshot,
        }
    );
    fallible_assert_eq!(valid.economic_effect, hygiene_only());
    fallible_assert_eq!(
        valid.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );

    ev.protection = Observed::Missing;
    let missing = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        missing.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ProtectionState
        ))
    );
    fallible_assert_eq!(missing.evidence.age_days, Some(OLD_SNAPSHOT_AGE_DAYS));
    fallible_assert_eq!(missing.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(missing.remediation, None);

    ev.protection = Observed::Partial;
    let partial = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        partial.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ProtectionState
        ))
    );
    fallible_assert_eq!(partial.evidence.age_days, Some(OLD_SNAPSHOT_AGE_DAYS));
    fallible_assert_eq!(partial.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(partial.remediation, None);

    for state in [
        ProtectionState::LegalHold,
        ProtectionState::VaultLock,
        ProtectionState::RetainedPolicy,
    ] {
        ev.protection = Observed::Known(state);
        let protected = evaluate_wbackup01(&ev);
        fallible_assert_eq!(
            protected.disposition,
            Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            }
        );
        fallible_assert_eq!(protected.evidence.age_days, Some(OLD_SNAPSHOT_AGE_DAYS));
        fallible_assert_eq!(protected.economic_effect, no_verified_opportunity());
        fallible_assert_eq!(protected.remediation, None);
    }

    ev.protection = Observed::Known(ProtectionState::Unprotected);
    let recovered = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        recovered.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::UnreferencedEbsSnapshot,
        }
    );
    fallible_assert_eq!(recovered.economic_effect, hygiene_only());
    fallible_assert_eq!(
        recovered.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );
    Ok(())
}

#[test]
fn ebs_missing_window_end_has_no_published_age() -> Result<(), Box<dyn Error>> {
    let mut ev = ebs_p_evidence();
    ev.window_end_epoch_day = Observed::Missing;
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::ObservationWindowEnd
        ))
    );
    fallible_assert_eq!(result.evidence.age_days, None);
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);
    Ok(())
}

#[test]
fn ebs_missing_creation_time_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let ev = ebs_evidence(
        Observed::Missing,
        Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    fallible_assert_eq!(result.evidence.age_days, None);
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);
    Ok(())
}

#[test]
fn zero_day_backup_snapshot_uses_observation_window_end() -> Result<(), Box<dyn Error>> {
    let rds = evaluate_wbackup01(&rds_evidence(
        Observed::Known(0),
        Observed::Known(0),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ));
    fallible_assert_eq!(rds.evidence.age_days, Some(0));
    fallible_assert_eq!(
        rds.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AgeDays(0),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(91),
        })
    );
    let ebs = evaluate_wbackup01(&ebs_evidence(
        Observed::Known(0),
        Observed::Known(0),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    ));
    fallible_assert_eq!(ebs.evidence.age_days, Some(0));
    fallible_assert_eq!(
        ebs.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AgeDays(0),
            threshold_or_counterexample: PredicateObserved::AgeThresholdDays(91),
        })
    );
    Ok(())
}

#[test]
fn threshold_is_exact_on_both_sides() -> Result<(), Box<dyn Error>> {
    fallible_assert_eq!(
        classify_old_manual(
            Observed::Known(0),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ),
        super_check_outcome_waste(OLD_SNAPSHOT_AGE_DAYS)
    );
    fallible_assert_eq!(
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
    fallible_assert_eq!(
        classify_unreferenced_ebs(
            Observed::Known(0),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
            Observed::Known(ProtectionState::Unprotected),
        ),
        super_check_outcome_waste(OLD_SNAPSHOT_AGE_DAYS)
    );
    fallible_assert_eq!(
        classify_unreferenced_ebs(
            Observed::Known(1),
            Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
            Observed::Known(ProtectionState::Unprotected),
        ),
        inventory_assessment::waste::wbackup01::CoreOutcome::BelowAgeThreshold {
            observed_age_days: OLD_SNAPSHOT_AGE_DAYS - 1
        }
    );
    Ok(())
}

fn super_check_outcome_waste(age: i64) -> inventory_assessment::waste::wbackup01::CoreOutcome {
    inventory_assessment::waste::wbackup01::CoreOutcome::Waste { age_days: age }
}

#[test]
fn created_after_window_end_is_invalid_observation() -> Result<(), Box<dyn Error>> {
    let ev = rds_evidence(
        Observed::Known(100),
        Observed::Known(90),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let result = evaluate_wbackup01(&ev);
    fallible_assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
            created_at_epoch_day: SNAPSHOT_OBSERVED_AT_EPOCH_DAY + 10,
            window_end_epoch_day: SNAPSHOT_OBSERVED_AT_EPOCH_DAY,
        })
    );
    fallible_assert_eq!(result.evidence.age_days, None);
    Ok(())
}

#[test]
fn kind_isolation_one_id_per_subject() -> Result<(), Box<dyn Error>> {
    let rds = old_manual_p_evidence();
    let ebs = ebs_p_evidence();
    fallible_assert_eq!(evaluate_wbackup01(&rds).id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(
        evaluate_wbackup01(&ebs).id,
        CheckId::UnreferencedEbsSnapshot
    );

    let wrong = classify(CheckId::UnreferencedEbsSnapshot, &rds);
    fallible_assert_eq!(wrong.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        wrong.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    let wrong2 = classify(CheckId::OldManualDbSnapshot, &ebs);
    fallible_assert_eq!(
        wrong2.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    Ok(())
}

#[test]
fn duplicate_evidence_is_one_item_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let p1 = old_manual_p_evidence();
    let p2 = old_manual_p_evidence();
    let pack = evaluate_pack(&[p1, p2]);
    fallible_assert_eq!(pack.len(), 1);
    fallible_assert_eq!(item(&pack, 0)?.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(item(&pack, 0)?.evidence.snapshot_id, RDS_ARN);

    let mut other = old_manual_p_evidence();
    other.snapshot_id = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T9".to_string();
    let pack2 = evaluate_pack(&[old_manual_p_evidence(), other]);
    fallible_assert_eq!(pack2.len(), 2);
    let ebs_pack = evaluate_pack(&[ebs_p_evidence(), old_manual_p_evidence()]);
    fallible_assert_eq!(ebs_pack.len(), 2);
    fallible_assert_eq!(item(&ebs_pack, 0)?.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(item(&ebs_pack, 1)?.id, CheckId::OldManualDbSnapshot);
    Ok(())
}

#[test]
fn same_facts_with_different_provenance_conflict_in_both_orders() -> Result<(), Box<dyn Error>> {
    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let first = ebs_p_evidence();
    let mut stale = first.clone();
    stale.evidence_reference = EvidenceReference::from_bytes([9; 32]);

    for evidence in [[first.clone(), stale.clone()], [stale, first]] {
        let pack = evaluate_pack(&evidence);
        fallible_assert_eq!(pack.len(), 1);
        fallible_assert_eq!(item(&pack, 0)?.id, CheckId::UnreferencedEbsSnapshot);
        fallible_assert_eq!(
            item(&pack, 0)?.disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence),
        );
        fallible_assert_eq!(item(&pack, 0)?.evidence.age_days, None);
        fallible_assert_eq!(item(&pack, 0)?.evidence.size_bytes, None);
        fallible_assert_eq!(item(&pack, 0)?.remediation, None);
        fallible_assert_eq!(item(&pack, 0)?.economic_effect, no_verified_opportunity());
        fallible_assert_eq!(
            savings_recommendation_current_only(
                &view,
                item(&pack, 0)?,
                None,
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(ProjectionRejection::NotAWasteFinding),
        );
        fallible_assert_eq!(
            recommendations_for_pack(&view, &evidence, None, "USD", BillingPeriod::Monthly,),
            Ok(Vec::new()),
        );
    }
    Ok(())
}

#[test]
fn observation_window_must_match_the_provenance_interval() -> Result<(), Box<dyn Error>> {
    let mut evidence = old_manual_p_evidence();
    evidence.window_end_epoch_day = Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY - 30);
    evidence.created_at_epoch_day =
        Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY - 30 - OLD_SNAPSHOT_AGE_DAYS);
    let boundary = evaluate_wbackup01(&evidence);
    fallible_assert!(matches!(
        boundary.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::OldManualDbSnapshot,
        }
    ));

    evidence = old_manual_p_evidence();
    evidence.window_end_epoch_day = Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY + 91);
    let result = evaluate_wbackup01(&evidence);
    fallible_assert_eq!(result.id, CheckId::OldManualDbSnapshot);
    fallible_assert!(matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIntervalMismatch { .. })
    ));
    fallible_assert_eq!(result.evidence.age_days, None);
    fallible_assert_eq!(result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(result.remediation, None);

    evidence.window_end_epoch_day = Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY - 31);
    let next_result = evaluate_wbackup01(&evidence);
    fallible_assert!(matches!(
        next_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIntervalMismatch { .. })
    ));
    fallible_assert_eq!(next_result.evidence.age_days, None);
    fallible_assert_eq!(next_result.remediation, None);

    let mut ebs = ebs_p_evidence();
    ebs.window_end_epoch_day = Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY + 91);
    let backup_verdict = evaluate_wbackup01(&ebs);
    fallible_assert_eq!(backup_verdict.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert!(matches!(
        backup_verdict.disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIntervalMismatch { .. })
    ));
    fallible_assert_eq!(backup_verdict.evidence.age_days, None);
    fallible_assert_eq!(backup_verdict.evidence.size_bytes, None);
    fallible_assert_eq!(backup_verdict.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(backup_verdict.remediation, None);

    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let current = ebs_p_evidence();
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");
    let accepted = recommendations_for_pack(
        &view,
        std::slice::from_ref(&current),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(accepted.len(), 1);
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &accepted)?, expected);

    let mut interval_rejected = current.clone();
    interval_rejected.window_end_epoch_day = Observed::Known(SNAPSHOT_OBSERVED_AT_EPOCH_DAY + 91);
    let interval_result = evaluate_wbackup01(&interval_rejected);
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &interval_result,
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::EvidenceProvenanceMismatch),
    );
    fallible_assert_eq!(
        recommendations_for_pack(
            &view,
            std::slice::from_ref(&interval_rejected),
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(Vec::new()),
    );

    let recovered = recommendations_for_pack(
        &view,
        std::slice::from_ref(&current),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(recovered.len(), 1);
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &recovered)?, expected);

    let pack = evaluate_pack(&[ebs_p_evidence(), ebs]);
    fallible_assert_eq!(pack.len(), 1);
    fallible_assert_eq!(
        item(&pack, 0)?.disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence),
    );
    fallible_assert_eq!(item(&pack, 0)?.evidence.age_days, None);
    fallible_assert_eq!(item(&pack, 0)?.evidence.size_bytes, None);
    fallible_assert_eq!(item(&pack, 0)?.economic_effect, no_verified_opportunity());
    Ok(())
}

#[test]
fn conflicting_duplicate_evidence_is_not_order_dependent_or_a_finding() -> Result<(), Box<dyn Error>>
{
    let first = old_manual_p_evidence();
    let mut conflicting = first.clone();
    conflicting.created_at_epoch_day = Observed::Missing;

    for evidence in [[first.clone(), conflicting.clone()], [conflicting, first]] {
        let pack = evaluate_pack(&evidence);
        fallible_assert_eq!(pack.len(), 1);
        fallible_assert_eq!(item(&pack, 0)?.id, CheckId::OldManualDbSnapshot);
        fallible_assert_eq!(
            item(&pack, 0)?.disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence),
        );
        fallible_assert_eq!(item(&pack, 0)?.evidence.age_days, None);
        fallible_assert_eq!(item(&pack, 0)?.evidence.size_bytes, None);
        fallible_assert_eq!(item(&pack, 0)?.remediation, None);
        fallible_assert_eq!(item(&pack, 0)?.economic_effect, no_verified_opportunity());
    }
    Ok(())
}

#[test]
fn conflicting_ebs_quantity_duplicates_are_unknown_in_either_order() -> Result<(), Box<dyn Error>> {
    let first = ebs_p_evidence();
    let mut conflicting = first.clone();
    conflicting.size_bytes = Observed::Missing;

    for evidence in [[first.clone(), conflicting.clone()], [conflicting, first]] {
        let pack = evaluate_pack(&evidence);
        fallible_assert_eq!(pack.len(), 1);
        fallible_assert_eq!(item(&pack, 0)?.id, CheckId::UnreferencedEbsSnapshot);
        fallible_assert_eq!(
            item(&pack, 0)?.disposition,
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence),
        );
        fallible_assert_eq!(item(&pack, 0)?.evidence.age_days, None);
        fallible_assert_eq!(item(&pack, 0)?.evidence.size_bytes, None);
        fallible_assert_eq!(item(&pack, 0)?.remediation, None);
        fallible_assert_eq!(item(&pack, 0)?.economic_effect, no_verified_opportunity());
    }
    Ok(())
}

#[test]
fn valid_case_followed_by_rejected_case_has_no_stale_publication() -> Result<(), Box<dyn Error>> {
    let valid = old_manual_p_evidence();
    let mut rejected = rds_evidence(
        Observed::Missing,
        Observed::Known(0),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    rejected.snapshot_id = "arn:aws:rds:us-east-1:111122223333:db-snapshot:T2".to_string();
    let pack = evaluate_pack(&[valid, rejected]);
    fallible_assert_eq!(pack.len(), 2);
    fallible_assert_eq!(
        item(&pack, 0)?.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::OldManualDbSnapshot,
        }
    );
    fallible_assert_eq!(item(&pack, 0)?.economic_effect, hygiene_only());
    fallible_assert_eq!(
        item(&pack, 1)?.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::SnapshotCreatedAt
        ))
    );
    fallible_assert_eq!(item(&pack, 1)?.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(item(&pack, 1)?.remediation, None);
    for result in &pack {
        fallible_assert_eq!(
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
    Ok(())
}

#[test]
fn check_id_literals_are_exact_registered_ids() -> Result<(), Box<dyn Error>> {
    fallible_assert_eq!(
        CheckId::OldManualDbSnapshot.as_str(),
        "backup.old_manual_db_snapshot"
    );
    fallible_assert_eq!(
        CheckId::UnreferencedEbsSnapshot.as_str(),
        "backup.unreferenced_ebs_snapshot"
    );
    Ok(())
}

const SNAPSHOT_SOURCE: &[u8] = b"rds:DescribeDBSnapshots";

fn ebs_snapshot_resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    ebs_snapshot_resource_key_as_kind("AWS::EC2::Snapshot")
}

fn ebs_snapshot_resource_key_as_kind(kind: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse("111122223333")?,
        region: inventory_core::inventory::Region::parse("us-east-1")?,
        kind: inventory_core::inventory::Kind::parse(kind)?,
        id: inventory_core::inventory::ResourceId::parse(EBS_ARN)?,
    })
}

fn snapshot_resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    snapshot_resource_key_as_kind("AWS::RDS::DBSnapshot")
}

fn snapshot_resource_key_as_kind(kind: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse("111122223333")?,
        region: inventory_core::inventory::Region::parse("us-east-1")?,
        kind: inventory_core::inventory::Kind::parse(kind)?,
        id: inventory_core::inventory::ResourceId::parse(RDS_ARN)?,
    })
}

fn ebs_snapshot_finding() -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(12))?;
    scope.extend_from_slice(b"aws/111122223333");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: SNAPSHOT_OBSERVED_AT_MS,
        confidence_permille: 0,
        amount_basis: AmountBasis::KnownZero,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: CheckId::UnreferencedEbsSnapshot.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: EBS_ARN.as_bytes(),
            evidence_source: EBS_SCOPE_SOURCE.as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([8; 32]),
            period: 30,
            envelope,
        },
    )?)
}

fn snapshot_finding() -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(12))?;
    scope.extend_from_slice(b"aws/111122223333");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: SNAPSHOT_OBSERVED_AT_MS,
        confidence_permille: 0,
        amount_basis: AmountBasis::KnownZero,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: CheckId::OldManualDbSnapshot.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: RDS_ARN.as_bytes(),
            evidence_source: SNAPSHOT_SOURCE,
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 30,
            envelope,
        },
    )?)
}

fn snapshot_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    snapshot_view_for(finding, key, SNAPSHOT_SOURCE)
}

fn ebs_snapshot_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    snapshot_view_for(finding, key, EBS_SCOPE_SOURCE.as_bytes())
}

fn snapshot_view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'static [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "backup",
        status: SectionStatus::Complete,
        findings: &[finding],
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
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn snapshot_safe_report<'a>(
    view: &'a AssessmentView<'a>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &inner_policy)?)
}

fn priced_terms() -> (Option<&'static str>, &'static str, BillingPeriod) {
    (Some("12.50"), "USD", BillingPeriod::Monthly)
}

#[test]
fn unpriced_waste_finding_projects_only_an_unknown_coverage_row() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &result,
            priced_terms().0,
            priced_terms().1,
            priced_terms().2,
        ),
        Err(ProjectionRejection::PriceBindingNotProven),
    );
    let recommendation =
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Monthly)?;
    let safe = snapshot_safe_report(&view, true)?;
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

#[test]
fn current_only_projection_rejects_wrong_resource_kind_for_both_policies()
-> Result<(), Box<dyn Error>> {
    let rds_finding = snapshot_finding()?;
    let rds_key = snapshot_resource_key_as_kind("AWS::EC2::Snapshot")?;
    let rds_wrong_kind = snapshot_view(&rds_finding, &rds_key)?;
    let rds_result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &rds_wrong_kind,
            &rds_result,
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::SubjectIdentityMismatch),
    );

    let ebs_finding = ebs_snapshot_finding()?;
    let ebs_key = ebs_snapshot_resource_key_as_kind("AWS::RDS::DBSnapshot")?;
    let ebs_wrong_kind = ebs_snapshot_view(&ebs_finding, &ebs_key)?;
    let ebs_result = evaluate_wbackup01(&ebs_p_evidence());
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &ebs_wrong_kind,
            &ebs_result,
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::SubjectIdentityMismatch),
    );

    Ok(())
}

#[test]
fn ebs_waste_consumes_to_only_an_explicit_unpriced_row() -> Result<(), Box<dyn Error>> {
    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&ebs_p_evidence());
    fallible_assert_eq!(result.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(result.evidence.size_bytes, Some(10_737_418_240));

    let (amount, currency, period) = priced_terms();
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &result, amount, currency, period),
        Err(ProjectionRejection::PriceBindingNotProven),
    );
    let unpriced =
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Monthly)?;
    let safe = snapshot_safe_report(&view, true)?;
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &[unpriced])?,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

#[test]
fn snapshot_size_without_a_bound_price_is_never_priced() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(result.evidence.size_bytes, None);
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &result,
            priced_terms().0,
            priced_terms().1,
            priced_terms().2,
        ),
        Err(ProjectionRejection::PriceBindingNotProven),
    );

    let mut known_size = old_manual_p_evidence();
    known_size.size_bytes = Observed::Known(10_737_418_240);
    let known_size_result = evaluate_wbackup01(&known_size);
    fallible_assert_eq!(known_size_result.evidence.snapshot_id, RDS_ARN);
    fallible_assert_eq!(known_size_result.evidence.size_bytes, Some(10_737_418_240));
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &known_size_result,
            priced_terms().0,
            priced_terms().1,
            priced_terms().2,
        ),
        Err(ProjectionRejection::PriceBindingNotProven),
    );
    Ok(())
}

#[test]
fn non_finding_result_is_rejected_without_a_priced_row() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let below_threshold = evaluate_wbackup01(&rds_evidence(
        Observed::Known(1),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ));
    let not_assessed = evaluate_wbackup01(&rds_evidence(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ));
    let (amount, currency, period) = priced_terms();
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &below_threshold, amount, currency, period),
        Err(ProjectionRejection::NotAWasteFinding),
    );
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &not_assessed, amount, currency, period),
        Err(ProjectionRejection::NotAWasteFinding),
    );
    Ok(())
}

#[test]
fn unmatched_subject_or_rule_identity_is_rejected() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let foreign = evaluate_wbackup01(&ebs_p_evidence());
    let (amount, currency, period) = priced_terms();
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &foreign, amount, currency, period),
        Err(ProjectionRejection::HistoricalFinding),
    );
    let mut stale_snapshot = old_manual_p_evidence();
    stale_snapshot.snapshot_id =
        "arn:aws:rds:us-east-1:111122223333:db-snapshot:T-OTHER".to_string();
    let stale = evaluate_wbackup01(&stale_snapshot);
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &stale, amount, currency, period),
        Err(ProjectionRejection::HistoricalFinding),
    );
    Ok(())
}

#[test]
fn historical_only_finding_is_never_priced() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SNAPSHOT_SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "backup-current",
        status: SectionStatus::Complete,
        findings: &[&finding],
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
        source_links: &[(&key, SNAPSHOT_SOURCE)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    builder.replace_section(SectionInput {
        id: "backup-current",
        status: SectionStatus::Partial,
        findings: &[],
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
        source_links: &[(&key, SNAPSHOT_SOURCE)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_001,
    })?;
    let historical_view = builder.finish();
    fallible_assert_eq!(historical_view.sections().len(), 1);
    fallible_assert!(item(historical_view.sections(), 0)?.findings().is_empty());
    let history = historical_view.historical_sections();
    fallible_assert_eq!(history.len(), 1);
    fallible_assert_eq!(item(history, 0)?.findings().len(), 1);
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    let (amount, currency, period) = priced_terms();
    fallible_assert_eq!(
        savings_recommendation_current_only(&historical_view, &result, amount, currency, period,),
        Err(ProjectionRejection::HistoricalFinding),
    );
    Ok(())
}

#[test]
fn unknown_amount_projects_unknown_coverage_never_a_zero() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    let recommendation =
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Monthly)?;
    let safe = snapshot_safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    fallible_assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    fallible_assert!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn withheld_cost_consent_suppresses_unpriced_hygiene_recommendation() -> Result<(), Box<dyn Error>>
{
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    let (amount, currency, period) = (None, "USD", BillingPeriod::Monthly);
    let recommendation =
        savings_recommendation_current_only(&view, &result, amount, currency, period)?;
    let safe = snapshot_safe_report(&view, false)?;
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

#[test]
fn invalid_amount_or_currency_terms_are_rejected() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &result,
            Some("1.2.3"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::InvalidTerms),
    );
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &result,
            Some("12.50"),
            "usd",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::InvalidTerms),
    );
    Ok(())
}

#[test]
fn unpriced_then_rejected_then_recovered_binding_projects_only_unknown_cost()
#[test]
fn usd_monthly_terms_require_usd_and_monthly() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &result, None, "EUR", BillingPeriod::Monthly),
        Err(ProjectionRejection::InvalidTerms),
    );
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Annual),
        Err(ProjectionRejection::InvalidTerms),
    );
    fallible_assert_eq!(
        savings_recommendation_current_only(&view, &result, None, "EUR", BillingPeriod::Annual),
        Err(ProjectionRejection::InvalidTerms),
    );
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &result,
            Some("12.50"),
            "EUR",
            BillingPeriod::Annual
        ),
        Err(ProjectionRejection::InvalidTerms),
    );
    Ok(())
}

#[test]
fn unpriced_then_rejected_then_recovered_binding_projects_only_unknown_cost()
-> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let result = evaluate_wbackup01(&old_manual_p_evidence());
    let safe = snapshot_safe_report(&view, true)?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");

    let valid =
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Monthly)?;
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[valid])?, expected);

    let rejected = savings_recommendation_current_only(
        &view,
        &result,
        priced_terms().0,
        priced_terms().1,
        priced_terms().2,
    );
    fallible_assert_eq!(rejected, Err(ProjectionRejection::PriceBindingNotProven));
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);

    let recovered =
        savings_recommendation_current_only(&view, &result, None, "USD", BillingPeriod::Monthly)?;
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, expected);
    Ok(())
}

#[test]
fn ebs_valid_rejected_recovered_consumer_sequence_has_no_stale_publication()
-> Result<(), Box<dyn Error>> {
    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");

    let valid_result = evaluate_wbackup01(&ebs_p_evidence());
    let valid = savings_recommendation_current_only(
        &view,
        &valid_result,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[valid])?, expected);

    let rejected_result = evaluate_wbackup01(&ebs_evidence(
        Observed::Known(0),
        Observed::Known(OLD_SNAPSHOT_AGE_DAYS),
        Observed::Missing,
        Observed::Known(false),
        Observed::Known(false),
    ));
    fallible_assert_eq!(rejected_result.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        rejected_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
            MissingField::DependencyScope
        ))
    );
    fallible_assert_eq!(rejected_result.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(
        savings_recommendation_current_only(
            &view,
            &rejected_result,
            None,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionRejection::NotAWasteFinding)
    );
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);

    let recovered_result = evaluate_wbackup01(&ebs_p_evidence());
    let recovered = savings_recommendation_current_only(
        &view,
        &recovered_result,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, expected);
    Ok(())
}

#[test]
fn old_manual_pack_reaches_current_report_consumer() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let recommendations = recommendations_for_pack(
        &view,
        &[old_manual_p_evidence()],
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(recommendations.len(), 1);
    fallible_assert_eq!(item(&recommendations, 0)?.finding_id(), finding.stable_id());
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &recommendations)?,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    Ok(())
}

#[test]
fn old_manual_pack_consumer_rejects_adverse_then_recovers() -> Result<(), Box<dyn Error>> {
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");

    let valid = old_manual_p_evidence();
    let accepted = recommendations_for_pack(
        &view,
        std::slice::from_ref(&valid),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(accepted.len(), 1);
    fallible_assert_eq!(item(&accepted, 0)?.finding_id(), finding.stable_id());
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &accepted)?, expected);

    let mut missing = valid.clone();
    missing.window_end_epoch_day = Observed::Known(0);
    let rejected = evaluate_pack(std::slice::from_ref(&missing));
    fallible_assert_eq!(rejected.len(), 1);
    fallible_assert_eq!(item(&rejected, 0)?.id, CheckId::OldManualDbSnapshot);
    fallible_assert!(matches!(
        item(&rejected, 0)?.disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIntervalMismatch { .. })
    ));
    fallible_assert_eq!(item(&rejected, 0)?.evidence.age_days, None);
    fallible_assert_eq!(
        item(&rejected, 0)?.economic_effect,
        no_verified_opportunity()
    );
    fallible_assert_eq!(item(&rejected, 0)?.remediation, None);
    let no_recommendations = recommendations_for_pack(
        &view,
        std::slice::from_ref(&missing),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert!(no_recommendations.is_empty());
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &no_recommendations)?,
        SAVINGS_CSV_HEADER
    );

    let recovered = recommendations_for_pack(
        &view,
        std::slice::from_ref(&valid),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(recovered.len(), 1);
    fallible_assert_eq!(item(&recovered, 0)?.finding_id(), finding.stable_id());
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &recovered)?, expected);
    Ok(())
}

#[test]
fn old_manual_pack_consumer_threshold_is_exact_at_90_and_91_days() -> Result<(), Box<dyn Error>> {
    const CONTRACT_THRESHOLD_DAYS: i64 = 91;
    fallible_assert_eq!(OLD_SNAPSHOT_AGE_DAYS, CONTRACT_THRESHOLD_DAYS);
    let finding = snapshot_finding()?;
    let key = snapshot_resource_key()?;
    let view = snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");

    let at_threshold = old_manual_p_evidence();
    let threshold_result = evaluate_pack(std::slice::from_ref(&at_threshold));
    fallible_assert_eq!(threshold_result.len(), 1);
    fallible_assert_eq!(item(&threshold_result, 0)?.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(
        item(&threshold_result, 0)?.evidence.age_days,
        Some(OLD_SNAPSHOT_AGE_DAYS)
    );
    let threshold_recommendation = recommendations_for_pack(
        &view,
        std::slice::from_ref(&at_threshold),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(threshold_recommendation.len(), 1);
    fallible_assert_eq!(
        item(&threshold_recommendation, 0)?.finding_id(),
        finding.stable_id()
    );
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &threshold_recommendation)?,
        expected
    );

    let below_threshold = rds_evidence(
        Observed::Known(0),
        Observed::Known(90),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    let below_result = evaluate_pack(std::slice::from_ref(&below_threshold));
    fallible_assert_eq!(below_result.len(), 1);
    fallible_assert_eq!(item(&below_result, 0)?.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(item(&below_result, 0)?.evidence.age_days, Some(90));
    fallible_assert_eq!(
        item(&below_result, 0)?.economic_effect,
        no_verified_opportunity()
    );
    let below_recommendation = recommendations_for_pack(
        &view,
        std::slice::from_ref(&below_threshold),
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert!(below_recommendation.is_empty());
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &below_recommendation)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn same_subject_stale_provenance_is_rejected_then_current_pack_recovers()
-> Result<(), Box<dyn Error>> {
    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let expected =
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");

    let valid = recommendations_for_pack(
        &view,
        &[ebs_p_evidence()],
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(valid.len(), 1);
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &valid)?, expected);

    let mut stale = ebs_p_evidence();
    stale.evidence_reference = EvidenceReference::from_bytes([9; 32]);
    fallible_assert_eq!(
        recommendations_for_pack(&view, &[stale], None, "USD", BillingPeriod::Monthly,),
        Err(ProjectionRejection::EvidenceProvenanceMismatch),
    );

    let recovered = recommendations_for_pack(
        &view,
        &[ebs_p_evidence()],
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    fallible_assert_eq!(encode_savings_csv(&view, &safe, &recovered)?, expected);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xBACC_0001),
        ..ProptestConfig::default()
    })]

    #[test]
    fn backup_pack_consumer_matches_independent_age_oracle(age_days in 0_i64..=180) {
        prop_assert_eq!(
            classify_old_manual(
                Observed::Known(0),
                Observed::Known(0),
                Observed::Known(true),
                Observed::Known(ProtectionState::Unprotected),
            ),
            inventory_assessment::waste::wbackup01::CoreOutcome::BelowAgeThreshold {
                observed_age_days: 0,
            },
        );
        let finding = snapshot_finding()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let key = snapshot_resource_key()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let view = snapshot_view(&finding, &key)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let safe = snapshot_safe_report(&view, true)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let rds = rds_evidence(
            Observed::Known(0),
            Observed::Known(age_days),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        );
        let rds_pack = evaluate_pack(std::slice::from_ref(&rds));
        let rds_accepted = age_days >= 91;
        prop_assert_eq!(rds_pack.len(), 1);
        let rds_result = rds_pack.first()
            .ok_or_else(|| TestCaseError::fail("missing RDS pack result"))?;
        prop_assert_eq!(rds_result.id, CheckId::OldManualDbSnapshot);
        prop_assert_eq!(rds_result.evidence.age_days, Some(age_days));
        prop_assert_eq!(
            matches!(rds_result.disposition, Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::OldManualDbSnapshot,
            }),
            rds_accepted,
        );
        let rds_rows = recommendations_for_pack(
            &view,
            std::slice::from_ref(&rds),
            None,
            "USD",
            BillingPeriod::Monthly,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(rds_rows.len(), if rds_accepted { 1 } else { 0 });
        if rds_accepted {
            let rds_row = rds_rows.first()
                .ok_or_else(|| TestCaseError::fail("missing RDS consumer row"))?;
            prop_assert_eq!(rds_row.finding_id(), finding.stable_id());
            prop_assert_eq!(
                encode_savings_csv(&view, &safe, &rds_rows)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
            );
        } else {
            prop_assert_eq!(
                encode_savings_csv(&view, &safe, &rds_rows)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                SAVINGS_CSV_HEADER,
            );
        }

        let next_finding = ebs_snapshot_finding()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let next_key = ebs_snapshot_resource_key()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let next_view = ebs_snapshot_view(&next_finding, &next_key)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let next_safe = snapshot_safe_report(&next_view, true)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let ebs = ebs_evidence(
            Observed::Known(0),
            Observed::Known(age_days),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        );
        let ebs_pack = evaluate_pack(std::slice::from_ref(&ebs));
        prop_assert_eq!(ebs_pack.len(), 1);
        let ebs_result = ebs_pack.first()
            .ok_or_else(|| TestCaseError::fail("missing EBS pack result"))?;
        prop_assert_eq!(ebs_result.id, CheckId::UnreferencedEbsSnapshot);
        prop_assert_eq!(ebs_result.evidence.age_days, Some(age_days));
        prop_assert_eq!(
            matches!(ebs_result.disposition, Disposition::Finding {
                class: FindingClass::Waste,
                reason: FindingReason::UnreferencedEbsSnapshot,
            }),
            rds_accepted,
        );
        let ebs_rows = recommendations_for_pack(
            &next_view,
            std::slice::from_ref(&ebs),
            None,
            "USD",
            BillingPeriod::Monthly,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(ebs_rows.len(), if rds_accepted { 1 } else { 0 });
        if rds_accepted {
            let ebs_row = ebs_rows.first()
                .ok_or_else(|| TestCaseError::fail("missing EBS consumer row"))?;
            prop_assert_eq!(ebs_row.finding_id(), next_finding.stable_id());
            prop_assert_eq!(
                encode_savings_csv(&next_view, &next_safe, &ebs_rows)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
            );
        } else {
            prop_assert_eq!(
                encode_savings_csv(&next_view, &next_safe, &ebs_rows)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                SAVINGS_CSV_HEADER,
            );
        }
    }
}

#[test]
fn exact_duplicate_ebs_pack_projects_one_consumer_row() -> Result<(), Box<dyn Error>> {
    let pack = evaluate_pack(&[ebs_p_evidence(), ebs_p_evidence(), ebs_p_evidence()]);
    fallible_assert_eq!(pack.len(), 1);
    fallible_assert_eq!(item(&pack, 0)?.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(item(&pack, 0)?.evidence.snapshot_id, EBS_ARN);

    let finding = ebs_snapshot_finding()?;
    let key = ebs_snapshot_resource_key()?;
    let view = ebs_snapshot_view(&finding, &key)?;
    let safe = snapshot_safe_report(&view, true)?;
    let recommendations = pack
        .iter()
        .map(|result| {
            savings_recommendation_current_only(&view, result, None, "USD", BillingPeriod::Monthly)
        })
        .collect::<Result<Vec<_>, _>>()?;
    fallible_assert_eq!(recommendations.len(), 1);
    fallible_assert_eq!(
        encode_savings_csv(&view, &safe, &recommendations)?,
        format!("{SAVINGS_CSV_HEADER}111122223333,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}
