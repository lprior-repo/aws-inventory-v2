#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup02.rs"]
mod wbackup02;

use vstd::prelude::*;
use wbackup02::*;

verus! {

pub open spec fn expired_vol(days: Option<i128>, bytes: i128, rate: i128) -> RecoveryPointEvidence {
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
        days_since_expiry: days,
        observed_window_days: Some(31),
        storage_bytes: Some(bytes),
        storage_rate_per_byte_month: Some(rate),
        copy_storage_rate_per_byte_month: Some(rate),
    }
}

/// Deployed expired example: 45 days past the 31-day threshold, unprotected,
/// lifecycle configured, cost 100 bytes * 10/byte-month = 1000 >= 100 =>
/// Priced(1000), the expired ID only.
proof fn witness_expired_priced() {
    let ev = expired_vol(Some(45), 100, 10);
    let policy = policy_default();
    let outcome = classify(CheckId::ExpiredRecoveryPoint, ev, policy);
    assert(outcome == Classification::Priced { monthly_savings: 1000 });
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy) == Classification::NotEligible);
}

/// Deployed redundant example: same subject in two regions, no DR role,
/// complete inventory, copy cost 100 * 6 = 600 >= 100 => Priced(600),
/// the redundant ID only.
proof fn witness_redundant_priced() {
    let ev = redundant_base();
    let policy = policy_default();
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy) == Classification::Priced {
        monthly_savings: 600,
    });
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy) == Classification::BelowThreshold {
        delta: 0,
    });
}

/// Removing the expiry date makes the expired check NotAssessed with
/// MissingExpiryDate — no savings claimed.
proof fn witness_missing_expiry_not_assessed() {
    assert(classify(CheckId::ExpiredRecoveryPoint, expired_vol(None, 100, 10), policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingExpiryDate));
}

/// Removing storage bytes makes the expired check unknown rather than
/// inventing a zero-cost or priced result.
pub open spec fn missing_bytes_vol() -> RecoveryPointEvidence {
    let base = expired_vol(Some(45), 100, 10);
    RecoveryPointEvidence {
        storage_bytes: None,
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_missing_bytes_not_assessed() {
    assert(classify(CheckId::ExpiredRecoveryPoint, missing_bytes_vol(), policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingStorageBytes));
}

/// Removing the observation interval makes the expired check unknown.
pub open spec fn missing_window_vol() -> RecoveryPointEvidence {
    let base = expired_vol(Some(45), 100, 10);
    RecoveryPointEvidence {
        observed_window_days: None,
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_missing_window_not_assessed() {
    assert(classify(CheckId::ExpiredRecoveryPoint, missing_window_vol(), policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
}

/// Active counterexample: a manual snapshot run through the expired check
/// is NotEligible, so no savings is fabricated for the wrong source kind.
pub open spec fn expired_vol_manual(
    days: Option<i128>,
    bytes: i128,
    rate: i128,
) -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        kind: RecoveryPointKind::ManualSnapshot,
        subject_id: 7,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: days,
        observed_window_days: Some(31),
        storage_bytes: Some(bytes),
        storage_rate_per_byte_month: Some(rate),
        copy_storage_rate_per_byte_month: Some(rate),
    }
}

proof fn witness_manual_snapshot_not_eligible() {
    let ev = expired_vol_manual(Some(45), 100, 10);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::NotEligible);
}

/// Active counterexample for the redundant ID: a manual snapshot with
/// complete cross-region evidence is outside this Backup policy.
pub open spec fn redundant_base_manual() -> RecoveryPointEvidence {
    let base = redundant_base();
    RecoveryPointEvidence {
        kind: RecoveryPointKind::ManualSnapshot,
        subject_id: base.subject_id,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_manual_snapshot_redundant_not_eligible() {
    let ev = redundant_base_manual();
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy_default())
        == Classification::NotEligible);
}

/// A DR-role copy region is excluded, never priced as redundant.
pub open spec fn dr_role_base() -> RecoveryPointEvidence {
    let base = redundant_base();
    RecoveryPointEvidence {
        copy_region_dr_role: Some(true),
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_dr_role_excluded() {
    let ev = dr_role_base();
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy_default())
        == Classification::Excluded(ExclusionReason::DrRole));
}

/// A legal hold blocks cleanup guidance regardless of expiry depth.
pub open spec fn legal_hold_vol(
    days: Option<i128>,
    bytes: i128,
    rate: i128,
) -> RecoveryPointEvidence {
    let base = expired_vol(days, bytes, rate);
    RecoveryPointEvidence {
        legal_hold: Some(true),
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_legal_hold_excluded() {
    let ev = legal_hold_vol(Some(500), 1000, 10);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::Excluded(ExclusionReason::LegalHold));
}

/// Removing the resolved storage rate makes the expired check NotAssessed
/// with MissingStorageRate — pricing is never joined on a guess.
pub open spec fn missing_rate_vol(
    days: Option<i128>,
    bytes: i128,
    rate: i128,
) -> RecoveryPointEvidence {
    let base = expired_vol(days, bytes, rate);
    RecoveryPointEvidence {
        storage_rate_per_byte_month: None,
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_missing_rate_not_assessed() {
    let ev = missing_rate_vol(Some(45), 100, 10);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
}

/// Removing the copy-region inventory scope makes the redundant check
/// NotAssessed with MissingInventoryCoverage — no savings claim.
pub open spec fn incomplete_coverage_base() -> RecoveryPointEvidence {
    let base = redundant_base();
    RecoveryPointEvidence {
        copy_region_inventory_complete: None,
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    }
}

proof fn witness_incomplete_coverage_not_assessed() {
    let ev = incomplete_coverage_base();
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage));
}

/// Core either-side invariant, proven by case analysis for every
/// delta/threshold pair: pricing <=> (delta > 0 && delta >= threshold),
/// the claimed savings is exactly the delta on each side, and
/// BelowThreshold <=> the complement.
proof fn lemma_threshold_either_side(delta: i128, threshold: i128)
    ensures
        either_side(delta, threshold),
{
    reveal(either_side);
    reveal(threshold_classification_spec);
    let outcome = threshold_classification_spec(delta, threshold);
    match outcome {
        Classification::Priced { monthly_savings } => {
            assert(delta > 0 && delta >= threshold);
            assert(monthly_savings == delta);
            assert(either_side(delta, threshold));
        },
        Classification::BelowThreshold { delta: d } => {
            assert(delta <= 0 || delta < threshold);
            assert(d == delta);
            assert(either_side(delta, threshold));
        },
        _ => {},
    }
    assert(either_side(delta, threshold));
}

/// Direct symbolic boundary lemmas for the deployed threshold function.
proof fn lemma_threshold_priced(delta: i128, threshold: i128)
    requires
        delta > 0 && delta >= threshold,
    ensures
        threshold_classification_spec(delta, threshold) == (Classification::Priced {
            monthly_savings: delta,
        }),
{
    reveal(threshold_classification_spec);
}

proof fn lemma_threshold_below(delta: i128, threshold: i128)
    requires
        delta <= 0 || delta < threshold,
    ensures
        threshold_classification_spec(delta, threshold) == (Classification::BelowThreshold {
            delta,
        }),
{
    reveal(threshold_classification_spec);
}

/// Symbolic coverage over all delta/threshold shapes.
proof fn witness_threshold_either_side(delta: i128, threshold: i128)
    requires
        delta > 0 && delta >= threshold,
    ensures
        threshold_classification(delta, threshold) == (Classification::Priced {
            monthly_savings: delta,
        }),
{
    lemma_threshold_priced(delta, threshold);
}

proof fn witness_threshold_either_side_below(delta: i128, threshold: i128)
    requires
        delta <= 0 || delta < threshold,
    ensures
        threshold_classification(delta, threshold) == (Classification::BelowThreshold { delta }),
{
    lemma_threshold_below(delta, threshold);
}

/// For an in-range product, the deployed pricing path is exactly the
/// shared threshold decision on the mathematical product.
proof fn lemma_priced_storage_matches_checked_product(bytes: i128, rate: i128, threshold: i128)
    requires
        i128::MIN as int <= bytes as int * rate as int && bytes as int * rate as int
            <= i128::MAX as int,
    ensures
        priced_storage_spec(bytes, rate, threshold) == threshold_classification_spec(
            ((bytes as int * rate as int) as i128),
            threshold,
        ),
{
    reveal(checked_product_result_spec);
    reveal(priced_storage_spec);
    reveal(threshold_classification_spec);
    assert(checked_product_result_spec(bytes, rate) == Ok(((bytes as int * rate as int) as i128)));
}

/// Outside the i128 range, the same deployed path is explicitly unknown.
proof fn lemma_priced_storage_overflow(bytes: i128, rate: i128, threshold: i128)
    requires
        !(i128::MIN as int <= bytes as int * rate as int && bytes as int * rate as int
            <= i128::MAX as int),
    ensures
        priced_storage_spec(bytes, rate, threshold) == Classification::NotAssessed(
            NotAssessedReason::ArithmeticOverflow,
        ),
{
    reveal(checked_product_result_spec);
    reveal(priced_storage_spec);
    assert(checked_product_result_spec(bytes, rate) == Err(NotAssessedReason::ArithmeticOverflow));
}

/// Overflow witness: bytes * rate exceeds i128::MAX, so the shared checked
/// multiplication and full classify yield NotAssessed, never a priced claim.
proof fn witness_overflow_not_assessed() {
    let ev = expired_vol(Some(45), i128::MAX, 2);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Same for the redundant check: overflow on the copy-rate product is
/// NotAssessed, never priced.
pub open spec fn overflow_redundant_base() -> RecoveryPointEvidence {
    let base = redundant_base();
    RecoveryPointEvidence {
        copy_storage_rate_per_byte_month: Some(i128::MAX),
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        observed_window_days: base.observed_window_days,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
    }
}

proof fn witness_overflow_redundant_not_assessed() {
    let ev = overflow_redundant_base();
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy_default())
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Just-below-overflow witness: (i128::MAX / 2) * 2 is still in range and
/// prices at the real threshold, proving the overflow gate is exact.
proof fn witness_boundary_product_prices() {
    // Keep the arithmetic in int and prove representability before each
    // conversion to the executable i128 type.
    let bytes_int: int = i128::MAX as int / 2;
    assert(i128::MIN as int <= bytes_int && bytes_int <= i128::MAX as int);
    let bytes: i128 = bytes_int as i128;
    assert(bytes as int == bytes_int);
    let ev = expired_vol(Some(45), bytes, 2);
    let product_int: int = bytes as int * 2;
    assert(i128::MIN as int <= product_int && product_int <= i128::MAX as int);
    let product: i128 = product_int as i128;
    assert(product as int == product_int);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default()) == Classification::Priced {
        monthly_savings: product,
    });
    assert(classify(CheckId::RedundantCrossRegionCopy, ev, policy_default())
        == Classification::NotEligible);
}

/// Boundary exactness on concrete values: == flags, one below does not.
proof fn witness_threshold_boundary() {
    assert(threshold_classification(1000, 1000) == Classification::Priced {
        monthly_savings: 1000,
    });
    assert(threshold_classification(999, 1000) == Classification::BelowThreshold { delta: 999 });
    assert(threshold_classification(1001, 1000) == Classification::Priced {
        monthly_savings: 1001,
    });
}

/// Day-threshold exactness through the full expired classify: 31 days past
/// flags, 30 days past does not.
proof fn witness_day_boundary() {
    assert(classify(CheckId::ExpiredRecoveryPoint, expired_vol(Some(31), 100, 10), policy_default())
        == Classification::Priced { monthly_savings: 1000 });
    assert(classify(
        CheckId::RedundantCrossRegionCopy,
        expired_vol(Some(31), 100, 10),
        policy_default(),
    ) == Classification::NotEligible);
    assert(classify(CheckId::ExpiredRecoveryPoint, expired_vol(Some(30), 100, 10), policy_default())
        == Classification::BelowThreshold { delta: 30 });
}

/// A zero-cost expired point never prices: delta 0 is BelowThreshold.
proof fn witness_zero_cost_never_prices() {
    assert(classify(CheckId::ExpiredRecoveryPoint, expired_vol(Some(45), 0, 10), policy_default())
        == Classification::BelowThreshold { delta: 0 });
}

/// Non-priced assessment still retains typed window failure at the classifier.
proof fn witness_missing_window_retains_reason() {
    let base = expired_vol(Some(45), 100, 10);
    let ev = RecoveryPointEvidence {
        observed_window_days: None,
        subject_id: base.subject_id,
        kind: base.kind,
        primary_region: base.primary_region,
        copy_region: base.copy_region,
        copy_region_dr_role: base.copy_region_dr_role,
        copy_region_inventory_complete: base.copy_region_inventory_complete,
        legal_hold: base.legal_hold,
        vault_lock: base.vault_lock,
        lifecycle_configured: base.lifecycle_configured,
        days_since_expiry: base.days_since_expiry,
        storage_bytes: base.storage_bytes,
        storage_rate_per_byte_month: base.storage_rate_per_byte_month,
        copy_storage_rate_per_byte_month: base.copy_storage_rate_per_byte_month,
    };
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::NotAssessed(NotAssessedReason::MissingObservationWindow));
}

/// Production API witness: the public classifier computes the exact savings
/// for a one-byte priced point at one USD per byte-month (1,000,000 micros).
proof fn witness_usd_micros_are_not_whole_dollars() {
    let ev = expired_vol(Some(45), 1, 1_000_000);
    assert(classify(CheckId::ExpiredRecoveryPoint, ev, policy_default())
        == Classification::Priced { monthly_savings: 1_000_000 });
}

pub open spec fn redundant_base() -> RecoveryPointEvidence {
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
        // Keep the positive redundant fixture outside the expired ID's scope.
        days_since_expiry: Some(0),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(6),
    }
}

fn main() {
}

} // verus!
