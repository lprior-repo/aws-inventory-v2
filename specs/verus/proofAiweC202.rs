#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec202/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wec202.rs"]
mod wec202;

use vstd::prelude::*;
use wec202::*;

// These witnesses prove the deterministic classifier over already-resolved
// cent values. They do not prove EC2 offer lookup, date/scope validation, or
// USD-cent conversion; the consumer-boundary fixtures exercise that bridge.
verus! {

pub open spec fn obs(days: Option<i128>) -> ObservationEvidence {
    ObservationEvidence { lookback_days: days, required_min_days: 14 }
}

pub open spec fn mem_inst(
    kind: InstanceKind,
    gib: i128,
    peak: Option<i128>,
    lookback: Option<i128>,
    cost: i128,
    target: i128,
    exclusion: Option<Exclusion>,
) -> InstanceEvidence {
    InstanceEvidence {
        kind,
        provisioned_memory_gib: gib,
        observed_peak_memory_gib: peak,
        accelerator_count: 0,
        observed_peak_accelerator_pct: None,
        observation: obs(lookback),
        monthly_cost_cents: Some(cost),
        target_monthly_cost_cents: Some(target),
        instance_type_digest: None,
        exclusion,
    }
}

pub open spec fn accel_inst(
    count: i128,
    pct: Option<i128>,
    cost: i128,
    target: i128,
) -> InstanceEvidence {
    InstanceEvidence {
        kind: InstanceKind::AcceleratedComputing,
        provisioned_memory_gib: 96,
        observed_peak_memory_gib: None,
        accelerator_count: count,
        observed_peak_accelerator_pct: pct,
        observation: obs(Some(30)),
        monthly_cost_cents: Some(cost),
        target_monthly_cost_cents: Some(target),
        instance_type_digest: None,
        exclusion: None,
    }
}

/// A caller-supplied zero-day minimum cannot make a zero-day observation
/// eligible for savings; the actual pure classifier requires fourteen days.
proof fn witness_zero_day_requirement_not_assessed() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        InstanceEvidence {
            kind: InstanceKind::MemoryOptimized,
            provisioned_memory_gib: 256,
            observed_peak_memory_gib: Some(32),
            accelerator_count: 0,
            observed_peak_accelerator_pct: None,
            observation: ObservationEvidence { lookback_days: Some(0), required_min_days: 0 },
            monthly_cost_cents: Some(50000),
            target_monthly_cost_cents: Some(25000),
            instance_type_digest: None,
            exclusion: None,
        },
        cfg_default(),
    ) == Classification::NotAssessed(NotAssessedReason::ShortObservationWindow));
}

/// Deployed memory-optimized example: 256 GiB provisioned, 32 GiB observed
/// peak (12.5% <= 25% ceiling), costs 50000 -> 25000 => delta 25000 >= 1000
/// => Priced(25000), the oversized-memory ID only; the accelerator check on
/// the same instance is NotEligible.
proof fn witness_memory_priced() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::MemoryOptimized, 256, Some(32), Some(30), 50000, 25000, None),
        cfg_default(),
    ) == Classification::Priced { monthly_savings: 25000 });
    assert(classify_spec(
        CheckId::UnderusedAccelerator,
        mem_inst(InstanceKind::MemoryOptimized, 256, Some(32), Some(30), 50000, 25000, None),
        cfg_default(),
    ) == Classification::NotEligible);
}

/// Deployed accelerated example: 4 accelerators, 5% peak utilization
/// (<= 10% ceiling), costs 60000 -> 40000 => delta 20000 >= 1000 =>
/// Priced(20000), the underused-accelerator ID only; the memory check on
/// the same instance is NotEligible.
proof fn witness_accelerator_priced() {
    assert(classify_spec(
        CheckId::UnderusedAccelerator,
        accel_inst(4, Some(5), 60000, 40000),
        cfg_default(),
    ) == Classification::Priced { monthly_savings: 20000 });
    assert(classify_spec(
        CheckId::OversizedMemory,
        accel_inst(4, Some(5), 60000, 40000),
        cfg_default(),
    ) == Classification::NotEligible);
}

/// Removing the required observed signal makes the check NotAssessed with
/// MissingObservation — no savings claimed.
proof fn witness_missing_signal_not_assessed() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::MemoryOptimized, 256, None, Some(30), 50000, 25000, None),
        cfg_default(),
    ) == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

/// Removing the observation interval (lookback shorter than required) makes
/// the affected ID unknown via ShortObservationWindow.
proof fn witness_short_lookback_not_assessed() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::MemoryOptimized, 256, Some(32), Some(3), 50000, 25000, None),
        cfg_default(),
    ) == Classification::NotAssessed(NotAssessedReason::ShortObservationWindow));
}

/// Missing either monthly quote is NotAssessed; restoring the quote pair
/// recovers the priced result for the same deployed memory evidence.
fn witness_missing_price_and_recovery() {
    let evidence = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        50000,
        25000,
        None,
    );
    let missing_source = InstanceEvidence { monthly_cost_cents: None, ..evidence };
    let missing_target = InstanceEvidence { target_monthly_cost_cents: None, ..evidence };

    assert(classify(CheckId::OversizedMemory, missing_source, cfg_default())
        == Classification::NotAssessed(NotAssessedReason::MissingSourceCost));
    assert(classify(CheckId::OversizedMemory, missing_target, cfg_default())
        == Classification::NotAssessed(NotAssessedReason::MissingTargetCost));
    assert(classify(CheckId::OversizedMemory, evidence, cfg_default()) == Classification::Priced {
        monthly_savings: 25000,
    });
}

/// Protection exclusion blocks cleanup guidance: Excluded, never Priced.
proof fn witness_protection_excluded() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(
            InstanceKind::MemoryOptimized,
            256,
            Some(32),
            Some(30),
            50000,
            25000,
            Some(Exclusion::Protection),
        ),
        cfg_default(),
    ) == Classification::Excluded(Exclusion::Protection));
}

/// Active counterexample: a compute-optimized instance through the
/// oversized-memory check is NotEligible, so no savings is fabricated for
/// the wrong kind.
proof fn witness_wrong_kind_not_eligible() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::ComputeOptimized, 256, Some(32), Some(30), 50000, 25000, None),
        cfg_default(),
    ) == Classification::NotEligible);
}

/// Signal gate failure: peak 200 of 256 GiB (78% > 25%) stays
/// BelowThreshold despite a cheaper target.
proof fn witness_signal_gate_failure() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::MemoryOptimized, 256, Some(200), Some(30), 50000, 25000, None),
        cfg_default(),
    ) == Classification::BelowThreshold { delta: 25000 });
}

/// Negative source cost is InvalidCost, never a priced delta.
proof fn witness_negative_cost_invalid() {
    assert(classify_spec(
        CheckId::OversizedMemory,
        mem_inst(InstanceKind::MemoryOptimized, 256, Some(32), Some(30), -1i128, 25000i128, None),
        cfg_default(),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidCost));
}

/// Core either-side invariant, proven symbolically for every delta/threshold
/// pair: Priced iff delta >= threshold and savings == delta;
/// BelowThreshold iff delta < threshold or delta <= 0.
proof fn witness_threshold_either_side_symbolic() {
    assert(forall|delta: i128, threshold: i128| either_side_spec(delta, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
proof fn witness_threshold_boundary() {
    assert(threshold_classification_spec(1000, 1000) == Classification::Priced {
        monthly_savings: 1000,
    });
    assert(threshold_classification_spec(999, 1000) == Classification::BelowThreshold {
        delta: 999,
    });
    assert(threshold_classification_spec(1001, 1000) == Classification::Priced {
        monthly_savings: 1001,
    });
}

fn main() {
}

} // verus!
