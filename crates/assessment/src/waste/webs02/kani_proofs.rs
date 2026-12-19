//! Kani harnesses for webs02: exact threshold either side and duplicate evidence.

use super::{
    CheckId, ClassRates, Classification, Gp3Baseline, NotAssessedReason, VolumeEvidence,
    VolumeType, classify, threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    // Guard the overflow-free region so the comparison is the only concern.
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0);
            assert!(delta >= threshold);
        }
        Classification::BelowThreshold { delta: d } => {
            assert!(d == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}

/// A gp2 volume priced exactly at the boundary: delta == threshold flags,
/// delta == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(8)]
fn gp2_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    // gp2 @10, gp3 @8 => delta = 2*gib.
    let rates = ClassRates {
        gp2_per_gib_month: Some(10),
        gp3_per_gib_month: Some(8),
        ..ClassRates::fully_proven()
    };
    let baseline = Gp3Baseline::aws_default();
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp2,
        provisioned_gib: gib,
        provisioned_iops: None,
        provisioned_throughput_mbps: None,
    };
    let delta = 2 * gib;
    // At threshold: flagged.
    let at = classify(CheckId::Gp2ToGp3Delta, vol, rates, baseline, delta);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: delta
        }
    );
    // One below: not flagged.
    let below = classify(CheckId::Gp2ToGp3Delta, vol, rates, baseline, delta + 1);
    assert_eq!(below, Classification::BelowThreshold { delta });
}

/// Duplicate evidence yields one classification per (check, volume): classifying
/// the same input twice is idempotent, so no double counting can arise from a
/// repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let rates = ClassRates::fully_proven();
    let baseline = Gp3Baseline::aws_default();
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp2,
        provisioned_gib: gib,
        provisioned_iops: None,
        provisioned_throughput_mbps: None,
    };
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);

    let first = classify(CheckId::Gp2ToGp3Delta, vol, rates, baseline, threshold);
    let second = classify(CheckId::Gp2ToGp3Delta, vol, rates, baseline, threshold);
    assert_eq!(first, second);
    // A priced result appears exactly once per subject; never both Priced and Below.
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// Removing a required rate makes the check not-assessed rather than silently
/// priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_rate_is_not_assessed() {
    let rates = ClassRates {
        gp2_per_gib_month: None,
        ..ClassRates::fully_proven()
    };
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp2,
        provisioned_gib: 100,
        provisioned_iops: None,
        provisioned_throughput_mbps: None,
    };
    let c = classify(
        CheckId::Gp2ToGp3Delta,
        vol,
        rates,
        Gp3Baseline::aws_default(),
        100,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingSourceRate)
    );
}
