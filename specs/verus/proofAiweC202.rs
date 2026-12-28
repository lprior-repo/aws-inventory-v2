#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec202/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wec202.rs"]
mod wec202;

use crate::flux_core::threshold_exceeded_spec;
use vstd::prelude::*;
use wec202::*;

verus! {

exec fn policy_default() -> (result: Wec202Config)
    ensures
        result.memory_max_peak_pct == 25 && result.accelerator_max_peak_pct == 10
            && result.savings_threshold_cents == 1000,
{
    Wec202Config {
        memory_max_peak_pct: 25,
        accelerator_max_peak_pct: 10,
        savings_threshold_cents: 1000,
    }
}

exec fn obs(days: Option<i128>) -> (result: ObservationEvidence)
    ensures
        result.lookback_days == days && result.required_min_days == 14,
{
    ObservationEvidence { lookback_days: days, required_min_days: 14 }
}

exec fn mem_inst(
    kind: InstanceKind,
    gib: i128,
    peak: Option<i128>,
    lookback: Option<i128>,
    cost: Option<i128>,
    target: Option<i128>,
    exclusion: Option<Exclusion>,
) -> (result: InstanceEvidence)
    ensures
        result.kind == kind && result.provisioned_memory_gib == gib
            && result.observed_peak_memory_gib == peak && result.accelerator_count == 0
            && result.observed_peak_accelerator_pct == None && result.observation.lookback_days
            == lookback && result.observation.required_min_days == 14 && result.monthly_cost_cents
            == cost && result.target_monthly_cost_cents == target && result.instance_type_digest
            == None && result.exclusion == exclusion,
{
    InstanceEvidence {
        kind,
        provisioned_memory_gib: gib,
        observed_peak_memory_gib: peak,
        accelerator_count: 0,
        observed_peak_accelerator_pct: None,
        observation: obs(lookback),
        monthly_cost_cents: cost,
        target_monthly_cost_cents: target,
        #[cfg(not(inventory_verus))]
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion,
    }
}

exec fn accel_inst(
    count: i128,
    pct: Option<i128>,
    lookback: Option<i128>,
    cost: Option<i128>,
    target: Option<i128>,
) -> (result: InstanceEvidence)
    ensures
        result.kind == InstanceKind::AcceleratedComputing && result.provisioned_memory_gib == 96
            && result.observed_peak_memory_gib == None && result.accelerator_count == count
            && result.observed_peak_accelerator_pct == pct && result.observation.lookback_days
            == lookback && result.observation.required_min_days == 14 && result.monthly_cost_cents
            == cost && result.target_monthly_cost_cents == target && result.instance_type_digest
            == None && result.exclusion == None,
{
    InstanceEvidence {
        kind: InstanceKind::AcceleratedComputing,
        provisioned_memory_gib: 96,
        observed_peak_memory_gib: None,
        accelerator_count: count,
        observed_peak_accelerator_pct: pct,
        observation: obs(lookback),
        monthly_cost_cents: cost,
        target_monthly_cost_cents: target,
        #[cfg(not(inventory_verus))]
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_memory_pure_classifier_with_resolved_cost_inputs() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
        reveal(quantities_reason_spec);
        reveal(pct_reason_spec);
        reveal(cfg_valid_spec);
        reveal(classify_after_observation_spec);
        reveal(classify_costs_spec);
        reveal(memory_signal_ok_spec);
        reveal(accelerator_signal_ok_spec);
        reveal(threshold_classification_spec);
        reveal(threshold_exceeded_spec);
    }
    let evidence = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, evidence, cfg);
    assert(result == Classification::Priced { monthly_savings: 25000 });

    let cfg = policy_default();
    let result = classify(CheckId::UnderusedAccelerator, evidence, cfg);
    assert(result == Classification::NotEligible);
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_accelerator_pure_classifier_with_resolved_cost_inputs() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
        reveal(quantities_reason_spec);
        reveal(pct_reason_spec);
        reveal(cfg_valid_spec);
        reveal(classify_after_observation_spec);
        reveal(classify_costs_spec);
        reveal(memory_signal_ok_spec);
        reveal(accelerator_signal_ok_spec);
        reveal(threshold_classification_spec);
        reveal(threshold_exceeded_spec);
    }
    let evidence = accel_inst(4, Some(5), Some(30), Some(60000), Some(40000));
    let cfg = policy_default();
    let result = classify(CheckId::UnderusedAccelerator, evidence, cfg);
    assert(result == Classification::Priced { monthly_savings: 20000 });

    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, evidence, cfg);
    assert(result == Classification::NotEligible);
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_missing_signal_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
    }
    let evidence = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        None,
        Some(30),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, evidence, cfg);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_short_lookback_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
    }
    let evidence = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(3),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, evidence, cfg);
    assert(result == Classification::NotAssessed(NotAssessedReason::ShortObservationWindow));
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_missing_price_and_recovery() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
        reveal(quantities_reason_spec);
        reveal(pct_reason_spec);
        reveal(cfg_valid_spec);
        reveal(classify_after_observation_spec);
        reveal(classify_costs_spec);
        reveal(memory_signal_ok_spec);
        reveal(accelerator_signal_ok_spec);
        reveal(threshold_classification_spec);
        reveal(threshold_exceeded_spec);
    }
    let missing_source = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        None,
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, missing_source, cfg);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingSourceCost));

    let missing_target = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        None,
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, missing_target, cfg);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingTargetCost));

    let recovered = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, recovered, cfg);
    assert(result == Classification::Priced { monthly_savings: 25000 });
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_exclusions_block_guidance() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
    }
    let protected = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        Some(25000),
        Some(Exclusion::Protection),
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, protected, cfg);
    assert(result == Classification::Excluded(Exclusion::Protection));

    let retained = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        Some(25000),
        Some(Exclusion::Retention),
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, retained, cfg);
    assert(result == Classification::Excluded(Exclusion::Retention));
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_active_counterexamples() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
        reveal(quantities_reason_spec);
        reveal(pct_reason_spec);
        reveal(cfg_valid_spec);
        reveal(classify_after_observation_spec);
        reveal(classify_costs_spec);
        reveal(memory_signal_ok_spec);
        reveal(accelerator_signal_ok_spec);
        reveal(threshold_classification_spec);
        reveal(threshold_exceeded_spec);
    }
    let wrong_kind = mem_inst(
        InstanceKind::ComputeOptimized,
        256,
        Some(32),
        Some(30),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, wrong_kind, cfg);
    assert(result == Classification::NotEligible);

    let signal_failure = mem_inst(
        InstanceKind::MemoryOptimized,
        256,
        Some(200),
        Some(30),
        Some(50000),
        Some(25000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, signal_failure, cfg);
    assert(result == Classification::BelowThreshold { delta: 25000 });

    let no_accelerators = accel_inst(0, Some(5), Some(30), Some(60000), Some(40000));
    let cfg = policy_default();
    let result = classify(CheckId::UnderusedAccelerator, no_accelerators, cfg);
    assert(result == Classification::NotEligible);
}

#[cfg_attr(inventory_verus, verus_verify)]
fn witness_threshold_boundaries() {
    proof {
        reveal(classify_spec);
        reveal(eligible_spec);
        reveal(observation_reason_spec);
        reveal(quantities_reason_spec);
        reveal(pct_reason_spec);
        reveal(cfg_valid_spec);
        reveal(classify_after_observation_spec);
        reveal(classify_costs_spec);
        reveal(memory_signal_ok_spec);
        reveal(accelerator_signal_ok_spec);
        reveal(threshold_classification_spec);
        reveal(threshold_exceeded_spec);
    }
    let exact = mem_inst(
        InstanceKind::MemoryOptimized,
        50,
        Some(12),
        Some(30),
        Some(11000),
        Some(10000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, exact, cfg);
    assert(result == Classification::Priced { monthly_savings: 1000 });

    let below = mem_inst(
        InstanceKind::MemoryOptimized,
        50,
        Some(12),
        Some(30),
        Some(10999),
        Some(10000),
        None,
    );
    let cfg = policy_default();
    let result = classify(CheckId::OversizedMemory, below, cfg);
    assert(result == Classification::BelowThreshold { delta: 999 });

    let accelerator = accel_inst(4, Some(5), Some(30), Some(41000), Some(40000));
    let cfg = policy_default();
    let result = classify(CheckId::UnderusedAccelerator, accelerator, cfg);
    assert(result == Classification::Priced { monthly_savings: 1000 });
}

}
