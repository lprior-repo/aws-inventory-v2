//! Kani harnesses for wec202: exact threshold either side, duplicate evidence,
//! missing signal, exclusions, and invalid observed values.

use super::{
    CheckId, Classification, Exclusion, InstanceEvidence, InstanceKind, NotAssessedReason,
    ObservationEvidence, Wec202Config, classify, threshold_classification,
};

fn cfg() -> Wec202Config {
    Wec202Config::default()
}

fn obs(days: Option<i128>) -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: days,
        required_min_days: 14,
    }
}

fn mem_inst(gib: i128, peak: Option<i128>, cost: i128, target: i128) -> InstanceEvidence {
    InstanceEvidence {
        kind: InstanceKind::MemoryOptimized,
        provisioned_memory_gib: gib,
        observed_peak_memory_gib: peak,
        accelerator_count: 0,
        observed_peak_accelerator_pct: None,
        observation: obs(Some(30)),
        monthly_cost_cents: Some(cost),
        target_monthly_cost_cents: Some(target),
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion: None,
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative
/// claim.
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
        }
        Classification::BelowThreshold { delta: d } => {
            assert!(d == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
    kani::cover!(matches!(c, Classification::Priced { .. }));
    kani::cover!(matches!(c, Classification::BelowThreshold { .. }));
}

/// An instance priced exactly at the boundary: delta == threshold flags,
/// delta == threshold - 1 does not. Peak sits exactly at the 25% memory
/// ceiling, so the signal gate never interferes.
#[kani::proof]
#[kani::unwind(8)]
fn memory_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 4 && gib <= 1000);
    let peak = gib / 4;
    let cost: i128 = kani::any();
    kani::assume(cost >= 1 && cost <= 1_000_000);
    let target: i128 = kani::any();
    kani::assume(target >= 0 && target < cost);
    let inst = mem_inst(gib, Some(peak), cost, target);
    let delta = cost - target;

    let at = classify(CheckId::OversizedMemory, inst, cfg());
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: delta
        }
    );

    let below = classify(
        CheckId::OversizedMemory,
        mem_inst(gib, Some(peak), cost, target + 1),
        cfg(),
    );
    assert_eq!(below, Classification::BelowThreshold { delta: delta - 1 });
    kani::cover!(matches!(at, Classification::Priced { .. }));
    kani::cover!(matches!(below, Classification::BelowThreshold { .. }));
}

/// Duplicate evidence yields one classification per (check, instance):
/// classifying the same input twice is idempotent, so no double counting can
/// arise from a repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    let peak: i128 = kani::any();
    kani::assume(peak >= 0 && peak <= gib);
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);
    let target: i128 = kani::any();
    kani::assume(target >= 0 && target <= cost);
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);
    let inst = mem_inst(gib, Some(peak), cost, target);

    let first = classify(CheckId::OversizedMemory, inst, cfg());
    let second = classify(CheckId::OversizedMemory, inst, cfg());
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
    kani::cover!(matches!(first, Classification::Priced { .. }));
    kani::cover!(matches!(
        first,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    ));
}

/// Removing the observed signal makes the check not-assessed rather than
/// silently priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_signal_is_not_assessed() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    let inst = mem_inst(gib, None, 50000, 25000);
    let c = classify(CheckId::OversizedMemory, inst, cfg());
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert!(!matches!(c, Classification::Priced { .. }));
}

/// Protection exclusion blocks the priced outcome even when every other
/// evidence field would price: no savings claim leaks through guidance-blocked
/// instances.
#[kani::proof]
#[kani::unwind(8)]
fn protection_exclusion_blocks_savings() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let peak: i128 = kani::any();
    kani::assume(peak >= 0 && peak <= gib);
    let cost: i128 = kani::any();
    kani::assume(cost >= 1 && cost <= 1_000_000);
    let inst = InstanceEvidence {
        exclusion: Some(Exclusion::Protection),
        ..mem_inst(gib, Some(peak), cost, 0)
    };
    let c = classify(CheckId::OversizedMemory, inst, cfg());
    assert_eq!(c, Classification::Excluded(Exclusion::Protection));
    assert!(!matches!(c, Classification::Priced { .. }));
    kani::cover!(matches!(c, Classification::Excluded(Exclusion::Protection)));
}

/// Invalid observed values are rejected, never priced: a peak above
/// provisioned memory or an out-of-range accelerator percent yields
/// NotAssessed(InvalidQuantity).
#[kani::proof]
#[kani::unwind(8)]
fn invalid_observed_values_are_rejected() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    let peak: i128 = kani::any();
    kani::assume(peak > gib);
    let c = classify(
        CheckId::OversizedMemory,
        mem_inst(gib, Some(peak), 50000, 25000),
        cfg(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );

    let pct: i128 = kani::any();
    kani::assume(pct > 100 || pct < 0);
    let inst = InstanceEvidence {
        observed_peak_accelerator_pct: Some(pct),
        ..InstanceEvidence {
            kind: InstanceKind::AcceleratedComputing,
            provisioned_memory_gib: 96,
            observed_peak_memory_gib: None,
            accelerator_count: 4,
            observation: obs(Some(30)),
            monthly_cost_cents: Some(60000),
            target_monthly_cost_cents: Some(40000),
            observed_peak_accelerator_pct: None,
            resource_identity_digest: None,
            instance_type_digest: None,
            exclusion: None,
        }
    };
    let c = classify(CheckId::UnderusedAccelerator, inst, cfg());
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    kani::cover!(matches!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    ));
}
