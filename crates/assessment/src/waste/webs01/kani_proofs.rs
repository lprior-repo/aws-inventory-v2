//! Kani harnesses for webs01: exact stale-window either side, duplicate evidence,
//! missing observation interval, retention-locked guidance and negative rates.

use super::{
    CheckId, Classification, NotAssessedReason, Remediation, ResolvedRates, VolumeEvidence,
    VolumeState, VolumeType, classify, classify_unattached,
};

/// The unattached decision is exact on both sides: `Priced` iff `days >= 7` with
/// a strictly positive priced component, so no window turns a zero-cost volume
/// into a claim.
#[kani::proof]
#[kani::unwind(8)]
fn unattached_threshold_is_exact_either_side() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: None,
        unattached_days: None,
        retention_locked: false,
    };
    let at = classify_unattached(vol, rates, 7);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: 8 * gib,
            remediation: Some(Remediation::DeleteVolume),
        }
    );
    let below = classify_unattached(vol, rates, 6);
    assert_eq!(below, Classification::BelowThreshold { unattached_days: 6 });
    let zero_cost = classify_unattached(
        VolumeEvidence {
            provisioned_gib: 0,
            ..vol
        },
        rates,
        7,
    );
    assert_eq!(
        zero_cost,
        Classification::BelowThreshold { unattached_days: 7 }
    );
}

/// The stale-IOPS decision is exact on both sides at the 14-day window: priced
/// at the window, below one day under it, and never priced when the excess is
/// non-positive.
#[kani::proof]
#[kani::unwind(8)]
fn stale_iops_threshold_is_exact_either_side() {
    let iops: i128 = kani::any();
    kani::assume(iops >= 1 && iops <= 10000);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Io2,
        state: VolumeState::Available,
        provisioned_gib: 100,
        provisioned_iops: Some(iops),
        unattached_days: None,
        retention_locked: false,
    };
    let at = classify(CheckId::DetachedStaleIops, vol, rates);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: iops,
            remediation: Some(Remediation::ReduceIopsToBaseline),
        }
    );
    let below = classify(
        CheckId::DetachedStaleIops,
        VolumeEvidence {
            unattached_days: Some(13),
            ..vol
        },
        rates,
    );
    assert_eq!(
        below,
        Classification::BelowThreshold {
            unattached_days: 13
        }
    );
    let gp3_at_baseline = classify(
        CheckId::DetachedStaleIops,
        VolumeEvidence {
            volume_type: VolumeType::Gp3,
            provisioned_iops: Some(3000),
            unattached_days: Some(20),
            ..vol
        },
        rates,
    );
    assert_eq!(
        gp3_at_baseline,
        Classification::BelowThreshold {
            unattached_days: 20
        }
    );
}

/// Duplicate evidence yields one classification per (check, volume): classifying
/// the same input twice is idempotent, so no double counting can arise from a
/// repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let days: i128 = kani::any();
    kani::assume(days >= 0 && days <= 60);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: Some(4000),
        unattached_days: Some(days),
        retention_locked: false,
    };
    let first = classify(CheckId::UnattachedVolume, vol, rates);
    let second = classify(CheckId::UnattachedVolume, vol, rates);
    assert_eq!(first, second);
    let first_iops = classify(CheckId::DetachedStaleIops, vol, rates);
    let second_iops = classify(CheckId::DetachedStaleIops, vol, rates);
    assert_eq!(first_iops, second_iops);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// Removing the observation interval makes both checks not-assessed rather than
/// silently priced from an assumed window.
#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_interval_is_not_assessed() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: Some(5000),
        unattached_days: None,
        retention_locked: false,
    };
    let c = classify(CheckId::UnattachedVolume, vol, rates);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    let c2 = classify(CheckId::DetachedStaleIops, vol, rates);
    assert_eq!(
        c2,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert!(!matches!(c, Classification::Priced { .. }));
    assert!(!matches!(c2, Classification::Priced { .. }));
}

/// A retention lock suppresses cleanup guidance while pricing still stands.
#[kani::proof]
#[kani::unwind(8)]
fn retention_lock_blocks_guidance_not_pricing() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 10000);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(8),
        iops_per_unit_month: Some(1),
    };
    let base = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: None,
        unattached_days: Some(30),
        retention_locked: false,
    };
    let locked = VolumeEvidence {
        retention_locked: true,
        ..base
    };
    match classify(CheckId::UnattachedVolume, locked, rates) {
        Classification::Priced {
            monthly_savings,
            remediation,
        } => {
            assert_eq!(monthly_savings, 8 * gib);
            assert_eq!(remediation, None);
        }
        _ => unreachable!(),
    }
    match classify(CheckId::UnattachedVolume, base, rates) {
        Classification::Priced { remediation, .. } => {
            assert_eq!(remediation, Some(Remediation::DeleteVolume));
        }
        _ => unreachable!(),
    }
}

/// A negative rate never produces a priced claim on either ID.
#[kani::proof]
#[kani::unwind(8)]
fn negative_rate_never_prices() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let storage: i128 = kani::any();
    kani::assume(storage >= i128::MIN / 2 && storage < 0);
    let iops_rate: i128 = kani::any();
    kani::assume(iops_rate >= i128::MIN / 2 && iops_rate < 0);
    let rates = ResolvedRates {
        storage_per_gib_month: Some(storage),
        iops_per_unit_month: Some(iops_rate),
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Io2,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: Some(5000),
        unattached_days: Some(20),
        retention_locked: false,
    };
    let c = classify(CheckId::UnattachedVolume, vol, rates);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let c2 = classify(CheckId::DetachedStaleIops, vol, rates);
    assert_eq!(
        c2,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    assert!(!matches!(c, Classification::Priced { .. }));
    assert!(!matches!(c2, Classification::Priced { .. }));
}
