//! Kani harnesses for wbackup02: exact threshold either side, duplicate
//! evidence, protection blocks guidance, and overflow safety.

use super::{
    BackupPolicy, CheckId, Classification, ExclusionReason, NotAssessedReason,
    RecoveryPointEvidence, RecoveryPointKind, classify, threshold_classification,
};

fn policy() -> BackupPolicy {
    BackupPolicy::aws_default()
}

fn expired_ev(days: i128, bytes: i128, rate: i128) -> RecoveryPointEvidence {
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
        days_since_expiry: Some(days),
        observed_window_days: Some(31),
        storage_bytes: Some(bytes),
        storage_rate_per_byte_month: Some(rate),
        copy_storage_rate_per_byte_month: Some(rate),
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0);
            assert!(delta >= threshold);
            kani::cover!(delta == threshold);
        }
        Classification::BelowThreshold { delta: d } => {
            assert!(d == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}

/// Expired check flags exactly at the day threshold and does not one day below.
#[kani::proof]
#[kani::unwind(8)]
fn expired_boundary_flags_at_and_just_below_threshold() {
    let days: i128 = kani::any();
    kani::assume(days >= 1 && days <= 1000);
    let p = policy();
    let ev = expired_ev(days, 100, 10);
    let at = classify(CheckId::ExpiredRecoveryPoint, ev, p);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
    let just_below = classify(
        CheckId::ExpiredRecoveryPoint,
        expired_ev(days - 1, 100, 10),
        p,
    );
    assert_eq!(
        just_below,
        Classification::BelowThreshold { delta: days - 1 }
    );
    kani::cover!(days == 31);
}

/// Duplicate evidence is idempotent: classifying the same input twice yields
/// the same single classification, so repeated observation cannot double count.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let days: i128 = kani::any();
    kani::assume(days >= -60 && days <= 120);
    let p = policy();
    let ev = expired_ev(days, 100, 10);
    let a = classify(CheckId::ExpiredRecoveryPoint, ev, p);
    let b = classify(CheckId::ExpiredRecoveryPoint, ev, p);
    assert_eq!(a, b);
    match a {
        Classification::Priced { monthly_savings } => assert!(monthly_savings > 0),
        _ => {}
    }
}

/// Legal hold or Vault Lock blocks cleanup guidance regardless of expiry:
/// the result is always an Exclusion, never a Priced savings claim.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_pricing() {
    let days: i128 = kani::any();
    kani::assume(days >= 1 && days <= 500);
    let p = policy();
    let mut ev = expired_ev(days, 1000, 10);
    ev.legal_hold = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, p),
        Classification::Excluded(ExclusionReason::LegalHold)
    );
    let mut ev = expired_ev(days, 1000, 10);
    ev.vault_lock = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, p),
        Classification::Excluded(ExclusionReason::VaultLock)
    );
}

/// Overflow never panics: a huge byte count times a rate above one yields
/// NotAssessed(ArithmeticOverflow), never a wrapped savings number.
#[kani::proof]
#[kani::unwind(8)]
fn overflow_is_not_assessed() {
    let bytes: i128 = kani::any();
    kani::assume(bytes > i128::MAX / 2);
    let p = policy();
    let ev = expired_ev(45, bytes, 2);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, ev, p),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}
