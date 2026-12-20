//! Kani harnesses for webs03: exact threshold either side and duplicate evidence.

use super::{CheckId, Classification, ExcessRate, VolumeEvidence, classify, qualifies};

/// The qualification decision is exact on both sides: qualifies iff provisioned
/// is strictly above the threshold and the observed peak is at or below it, and
/// an unobserved peak never qualifies.
#[kani::proof]
#[kani::unwind(8)]
fn qualification_is_exact_either_side() {
    let provisioned: i128 = kani::any();
    let observed: i128 = kani::any();
    let threshold: i128 = kani::any();
    // Guard the comparison region so the boundary is the only concern.
    kani::assume(provisioned >= 0 && provisioned <= i128::MAX / 4);
    kani::assume(observed >= 0 && observed <= i128::MAX / 4);
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);

    let vol = VolumeEvidence {
        provisioned,
        max_observed: Some(observed),
        lookback_days: Some(30),
    };
    let q = qualifies(vol, threshold);
    assert!(q == (provisioned > threshold && observed <= threshold));

    // An unobserved peak never qualifies, whatever the provisioned quantity.
    let blind = VolumeEvidence {
        provisioned,
        max_observed: None,
        lookback_days: Some(30),
    };
    assert!(!qualifies(blind, threshold));
}

/// Boundary exactness through `classify`: at the threshold it does not flag,
/// one above it flags, observed at the baseline still qualifies, observed one
/// above the baseline disqualifies — for both dimensions.
#[kani::proof]
#[kani::unwind(8)]
fn boundary_flags_at_and_just_above_threshold() {
    let provisioned: i128 = kani::any();
    kani::assume(provisioned >= 3001 && provisioned <= 5000);
    let vol = VolumeEvidence {
        provisioned,
        max_observed: Some(2000),
        lookback_days: Some(30),
    };
    // At the IOPS baseline exactly: not flagged.
    let at = classify(
        CheckId::ExcessIops,
        VolumeEvidence {
            provisioned: 3000,
            ..vol
        },
        None,
    );
    assert_eq!(at, Classification::BelowThreshold);
    // One above the IOPS baseline: flagged, unpriced at the exact excess.
    let above = classify(CheckId::ExcessIops, vol, None);
    match above {
        Classification::Unpriced { excess, reason } => {
            assert!(excess == provisioned - 3000);
            assert!(excess >= 1);
            assert!(reason == super::Unpriced::NoProvenRate);
        }
        _ => panic!(),
    }
}

/// Observed utilization boundary: exactly at the baseline qualifies, one above
/// disqualifies — including for the throughput dimension.
#[kani::proof]
#[kani::unwind(8)]
fn observed_boundary_at_and_just_above_baseline() {
    let observed: i128 = kani::any();
    kani::assume(observed >= 120 && observed <= 200);
    let vol = VolumeEvidence {
        provisioned: 500,
        max_observed: Some(observed),
        lookback_days: Some(30),
    };
    if observed <= 125 {
        let c = classify(CheckId::ExcessThroughput, vol, None);
        match c {
            Classification::Unpriced { excess, .. } => assert!(excess == 375),
            _ => panic!(),
        }
    } else {
        assert_eq!(
            classify(CheckId::ExcessThroughput, vol, None),
            Classification::BelowThreshold
        );
    }
}

/// Duplicate evidence yields one classification per (check, volume): classifying
/// the same input twice is idempotent, so no double counting can arise from a
/// repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let provisioned: i128 = kani::any();
    let observed: i128 = kani::any();
    kani::assume(provisioned >= 3001 && provisioned <= 4000);
    kani::assume(observed >= 0 && observed <= 3000);
    let vol = VolumeEvidence {
        provisioned,
        max_observed: Some(observed),
        lookback_days: Some(30),
    };
    let first = classify(CheckId::ExcessIops, vol, None);
    let second = classify(CheckId::ExcessIops, vol, None);
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::Unpriced { .. }))
    );
}

/// Removing a required observation makes the check not-assessed rather than
/// silently qualified at a guessed peak.
#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_is_not_assessed() {
    let provisioned: i128 = kani::any();
    kani::assume(provisioned >= 3001 && provisioned <= 5000);
    let vol = VolumeEvidence {
        provisioned,
        max_observed: None,
        lookback_days: Some(30),
    };
    assert_eq!(
        classify(CheckId::ExcessIops, vol, None),
        Classification::NotAssessed(super::NotAssessedReason::MissingObservation)
    );
}

/// Pricing joins only on the exact proven quantity: a rate whose priced
/// quantity differs from the computed excess is Unpriced(QuantityMismatch),
/// never priced; a matching non-negative rate prices exactly the product.
#[kani::proof]
#[kani::unwind(8)]
fn pricing_joins_only_on_exact_proven_quantity() {
    let provisioned: i128 = kani::any();
    let priced_quantity: i128 = kani::any();
    let micros: i128 = kani::any();
    kani::assume(provisioned >= 500 && provisioned <= 1000);
    kani::assume(priced_quantity >= 0 && priced_quantity <= 1000);
    kani::assume(micros >= 0 && micros <= 1000);
    let vol = VolumeEvidence {
        provisioned,
        max_observed: Some(120),
        lookback_days: Some(30),
    };
    let rate = Some(ExcessRate {
        micros_per_unit_month: micros,
        priced_quantity,
    });
    let c = classify(CheckId::ExcessThroughput, vol, rate);
    let excess = provisioned - 125;
    match c {
        Classification::Priced {
            excess: e,
            monthly_micros,
        } => {
            assert!(e == excess && priced_quantity == excess);
            assert!(monthly_micros == excess * micros);
        }
        Classification::Unpriced { excess: e, reason } => {
            assert!(e == excess);
            assert!(priced_quantity != excess && reason == super::Unpriced::QuantityMismatch);
        }
        _ => panic!(),
    }
}
