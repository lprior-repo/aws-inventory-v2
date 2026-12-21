//! Behavior tests for the wbackup02 backup waste slice.

use inventory_assessment::waste::wbackup02::*;
use proptest::prelude::*;

const BYTES: i128 = 100;
const RATE: i128 = 10;

fn policy() -> BackupPolicy {
    BackupPolicy::aws_default()
}

fn expired_evidence(days_since_expiry: Option<i128>) -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry,
        observed_window_days: Some(31),
        storage_bytes: Some(BYTES),
        storage_rate_per_byte_month: Some(RATE),
        copy_storage_rate_per_byte_month: Some(RATE),
    }
}

fn redundant_evidence() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject_id: 9,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: Some(2),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(BYTES),
        storage_rate_per_byte_month: Some(RATE),
        copy_storage_rate_per_byte_month: Some(6),
    }
}

// ---- expired recovery point: positive, near-miss, insufficient evidence ----

#[test]
fn expired_priced_past_threshold_with_proven_cost() {
    // 45 days past expiry >= 31 threshold; cost 100*10 = 1000 >= 100.
    let c = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_evidence(Some(45)),
        policy(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn expired_exact_threshold_days_flags() {
    let c = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_evidence(Some(31)),
        policy(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn expired_one_day_below_threshold_does_not_flag() {
    let c = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_evidence(Some(30)),
        policy(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: 30 });
}

#[test]
fn expired_not_yet_expired_is_below_threshold() {
    // The contract's near-miss vector: expires in 30 days.
    let c = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_evidence(Some(-30)),
        policy(),
    );
    assert_eq!(c, Classification::BelowThreshold { delta: -30 });
}

#[test]
fn expired_missing_expiry_date_is_not_assessed() {
    let c = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_evidence(None),
        policy(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingExpiryDate)
    );
}

#[test]
fn expired_missing_lifecycle_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.lifecycle_configured = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    );
    ev.lifecycle_configured = Some(false);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    );
}

#[test]
fn expired_protection_state_unknown_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.legal_hold = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    );
    let mut ev = expired_evidence(Some(45));
    ev.vault_lock = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    );
}

#[test]
fn expired_legal_hold_is_excluded_without_savings() {
    let mut ev = expired_evidence(Some(45));
    ev.legal_hold = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::Excluded(ExclusionReason::LegalHold)
    );
}

#[test]
fn expired_vault_lock_is_excluded_without_savings() {
    let mut ev = expired_evidence(Some(45));
    ev.vault_lock = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::Excluded(ExclusionReason::VaultLock)
    );
}

#[test]
fn expired_manual_snapshot_is_not_eligible() {
    let mut ev = expired_evidence(Some(45));
    ev.kind = RecoveryPointKind::ManualSnapshot;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotEligible
    );
}

#[test]
fn expired_missing_rate_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_rate_per_byte_month = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn expired_missing_bytes_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingStorageBytes)
    );
}

#[test]
fn expired_negative_bytes_is_invalid_quantity() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = Some(-1);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn expired_negative_rate_is_invalid_rate() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_rate_per_byte_month = Some(-10);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn expired_observation_window_missing_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.observed_window_days = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[test]
fn expired_observation_window_too_short_is_not_assessed() {
    let mut ev = expired_evidence(Some(45));
    ev.observed_window_days = Some(0);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::ObservationWindowTooShort)
    );
}

#[test]
fn expired_cost_below_threshold_is_below_threshold() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = Some(10);
    ev.storage_rate_per_byte_month = Some(5);
    // cost 50 < 100 threshold.
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::BelowThreshold { delta: 50 }
    );
}

#[test]
fn expired_zero_cost_never_prices() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = Some(0);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::BelowThreshold { delta: 0 }
    );
}

// ---- redundant cross-region copy ----

#[test]
fn redundant_priced_same_subject_two_regions() {
    // cost = 100 bytes * 6 copy rate = 600 >= 100 threshold.
    let c = classify(
        CheckId::RedundantCrossRegionCopy,
        redundant_evidence(),
        policy(),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 600
        }
    );
}

#[test]
fn redundant_dr_role_region_is_excluded() {
    let mut ev = redundant_evidence();
    ev.copy_region_dr_role = Some(true);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::Excluded(ExclusionReason::DrRole)
    );
}

#[test]
fn redundant_missing_dr_role_is_not_assessed() {
    let mut ev = redundant_evidence();
    ev.copy_region_dr_role = None;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingDrRole)
    );
}

#[test]
fn redundant_incomplete_inventory_is_not_assessed() {
    let mut ev = redundant_evidence();
    ev.copy_region_inventory_complete = None;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    );
    let mut ev = redundant_evidence();
    ev.copy_region_inventory_complete = Some(false);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    );
}

#[test]
fn redundant_without_copy_is_not_eligible() {
    let mut ev = redundant_evidence();
    ev.copy_region = None;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotEligible
    );
}

#[test]
fn redundant_same_region_copy_is_not_eligible() {
    let mut ev = redundant_evidence();
    ev.copy_region = Some(ev.primary_region);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotEligible
    );
}

#[test]
fn redundant_policy_disabled_is_not_eligible() {
    let mut p = policy();
    p.redundant_copy_policy_enabled = false;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, redundant_evidence(), p),
        Classification::NotEligible
    );
}

#[test]
fn redundant_missing_observation_window_is_not_assessed() {
    let mut ev = redundant_evidence();
    ev.observed_window_days = None;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[test]
fn redundant_short_observation_window_is_not_assessed() {
    let mut ev = redundant_evidence();
    ev.observed_window_days = Some(0);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::ObservationWindowTooShort)
    );
}
#[test]
fn redundant_missing_copy_rate_is_not_assessed() {
    let mut ev = redundant_evidence();
    ev.copy_storage_rate_per_byte_month = None;
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn redundant_negative_bytes_is_invalid_quantity() {
    let mut ev = redundant_evidence();
    ev.storage_bytes = Some(-5);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn redundant_cost_below_threshold_is_below_threshold() {
    let mut ev = redundant_evidence();
    ev.storage_bytes = Some(10);
    ev.copy_storage_rate_per_byte_month = Some(5);
    // cost 50 < 100.
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, ev, policy()),
        Classification::BelowThreshold { delta: 50 }
    );
}

// ---- shared invariants ----

#[test]
fn invalid_policy_is_not_assessed_for_both_checks() {
    let mut p = policy();
    p.expiry_threshold_days = -1;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, expired_evidence(Some(45)), p),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, redundant_evidence(), p),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn each_check_is_independent_and_single() {
    // One evidence set that satisfies both checks yields one priced result
    // per check ID, never a merged claim.
    let ev = redundant_evidence();
    let expired = classify(CheckId::ExpiredRecoveryPoint, ev, policy());
    let redundant = classify(CheckId::RedundantCrossRegionCopy, ev, policy());
    assert_eq!(
        expired,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
    assert_eq!(
        redundant,
        Classification::Priced {
            monthly_savings: 600
        }
    );
    assert_ne!(
        CheckId::ExpiredRecoveryPoint.as_str(),
        CheckId::RedundantCrossRegionCopy.as_str()
    );
}

#[test]
fn duplicate_classification_is_idempotent() {
    let ev = expired_evidence(Some(45));
    let a = classify(CheckId::ExpiredRecoveryPoint, ev, policy());
    let b = classify(CheckId::ExpiredRecoveryPoint, ev, policy());
    assert_eq!(a, b);
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::ExpiredRecoveryPoint.as_str(),
        "wbackup02.expired_recovery_point"
    );
    assert_eq!(
        CheckId::RedundantCrossRegionCopy.as_str(),
        "wbackup02.redundant_cross_region_copy"
    );
}

#[test]
fn remediation_is_bound_per_check() {
    assert_eq!(
        CheckId::ExpiredRecoveryPoint.remediation(),
        Remediation::ReviewLifecyclePolicy
    );
    assert_eq!(
        CheckId::RedundantCrossRegionCopy.remediation(),
        Remediation::VerifyCopyPolicyAndRetention
    );
}

#[test]
fn negative_threshold_never_prices_zero_or_loss() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = Some(100);
    ev.storage_rate_per_byte_month = Some(0);
    let mut p = policy();
    p.min_priced_monthly_cost = 0;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, p),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xBACC_0202),
        ..ProptestConfig::default()
    })]

    #[test]
    fn each_public_backup_check_prices_only_its_own_region_component(
        bytes in 1_i128..=100_000,
        primary_rate in 0_i128..=100_000,
        copy_rate in 100_001_i128..=200_000,
        expiry_threshold in 0_i128..=365,
        expiry_age_margin in 0_i128..=365,
        minimum_window in 0_i128..=365,
        window_margin in 0_i128..=365,
        expired_cost_threshold in 0_i128..=20_000_000_000,
        redundant_cost_threshold in 0_i128..=20_000_000_000,
    ) -> Result<(), TestCaseError> {
        let policy = BackupPolicy {
            expiry_threshold_days: expiry_threshold,
            min_priced_monthly_cost: expired_cost_threshold,
            min_observation_window_days: minimum_window,
            redundant_copy_policy_enabled: true,
            min_redundant_monthly_cost: redundant_cost_threshold,
        };
        let evidence = RecoveryPointEvidence {
            subject_id: 7,
            kind: RecoveryPointKind::AwsBackupVault,
            primary_region: 1,
            copy_region: Some(2),
            copy_region_dr_role: Some(false),
            copy_region_inventory_complete: Some(true),
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: Some(
                expiry_threshold
                    .checked_add(expiry_age_margin)
                    .ok_or_else(|| TestCaseError::fail("bounded expiry addition overflowed"))?,
            ),
            observed_window_days: Some(
                minimum_window
                    .checked_add(window_margin)
                    .ok_or_else(|| TestCaseError::fail("bounded window addition overflowed"))?,
            ),
            storage_bytes: Some(bytes),
            storage_rate_per_byte_month: Some(primary_rate),
            copy_storage_rate_per_byte_month: Some(copy_rate),
        };
        let primary_cost = bytes
            .checked_mul(primary_rate)
            .ok_or_else(|| TestCaseError::fail("bounded primary cost overflowed"))?;
        let copy_cost = bytes
            .checked_mul(copy_rate)
            .ok_or_else(|| TestCaseError::fail("bounded copy cost overflowed"))?;
        let expected_expired = if primary_cost > 0 && primary_cost >= expired_cost_threshold {
            Classification::Priced {
                monthly_savings: primary_cost,
            }
        } else {
            Classification::BelowThreshold { delta: primary_cost }
        };
        let expected_redundant = if copy_cost > 0 && copy_cost >= redundant_cost_threshold {
            Classification::Priced {
                monthly_savings: copy_cost,
            }
        } else {
            Classification::BelowThreshold { delta: copy_cost }
        };
        prop_assert_eq!(
            classify(CheckId::ExpiredRecoveryPoint, evidence, policy),
            expected_expired,
            "expired check must price only primary-region storage"
        );
        prop_assert_eq!(
            classify(CheckId::RedundantCrossRegionCopy, evidence, policy),
            expected_redundant,
            "redundant-copy check must price only copy-region storage"
        );
        Ok(())
    }
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let mut ev = expired_evidence(Some(45));
    ev.storage_bytes = Some(i128::MAX);
    ev.storage_rate_per_byte_month = Some(2);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, policy()),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}
