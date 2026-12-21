#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda03.rs"]
mod wlambda03;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wlambda03::*;

fn evidence(
    memory_allocated: i128,
    memory_measured: i128,
    storage_allocated: i128,
    storage_measured: i128,
    billed: i128,
    observation: i128,
) -> (result: LambdaEvidence)
    ensures
        result.allocated_memory_mb == memory_allocated,
        result.measured_memory_mb == memory_measured,
        result.allocated_storage_mb == storage_allocated,
        result.measured_storage_mb == storage_measured,
        result.billed_gb_seconds == billed,
        result.observation_seconds == observation,
{
    LambdaEvidence {
        allocated_memory_mb: memory_allocated,
        measured_memory_mb: memory_measured,
        allocated_storage_mb: storage_allocated,
        measured_storage_mb: storage_measured,
        billed_gb_seconds: billed,
        observation_seconds: observation,
    }
}

fn resolved_memory_rate() -> (result: LambdaRates)
    ensures
        result.verified_check == Some(CheckId::LowMeasuredMemory),
        result.verified_usd_scaled_units_per_gb_second == Some(10_000i128),
{
    LambdaRates::modeled_verified_quote_for(CheckId::LowMeasuredMemory, 10_000i128)
}

fn resolved_storage_rate() -> (result: LambdaRates)
    ensures
        result.verified_check == Some(CheckId::OverallocatedEphemeralStorage),
        result.verified_usd_scaled_units_per_gb_second == Some(10_000i128),
{
    LambdaRates::modeled_verified_quote_for(CheckId::OverallocatedEphemeralStorage, 10_000i128)
}

fn witness_memory_delta() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 150 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 1, 8, 2, 200, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_non_divisible_delta() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 999 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(1024, 1, 8, 2, 1, 600),
        LambdaRates::modeled_verified_quote_for(CheckId::LowMeasuredMemory, 10_000_000),
        1,
    )
}

fn witness_storage_delta() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 180 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::OverallocatedEphemeralStorage,
        evidence(4, 1, 10, 1, 200, 600),
        resolved_storage_rate(),
        100,
    )
}

fn witness_check_dimension_isolated() {
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    let memory_a = classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 1, 8, 2, 200, 600),
        resolved_memory_rate(),
        100,
    );
    let memory_b = classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 1, 10, 1, 200, 600),
        resolved_memory_rate(),
        100,
    );
    let storage = classify(
        CheckId::OverallocatedEphemeralStorage,
        evidence(4, 1, 10, 1, 200, 600),
        resolved_storage_rate(),
        100,
    );
    assert(memory_a == (Classification::Priced { monthly_savings: 150 }));
    assert(memory_b == memory_a);
    assert(storage == (Classification::Priced { monthly_savings: 180 }));
}

fn witness_exact_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(2, 1, 8, 2, 200, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { monthly_cost: 99 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(2, 1, 8, 2, 198, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_above_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 101 }),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(2, 1, 8, 2, 202, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_other_check_rejects_memory_rate() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    classify(
        CheckId::OverallocatedEphemeralStorage,
        evidence(4, 1, 8, 2, 200, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_active_counterexample_is_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 4, 8, 2, 200, 600),
        resolved_memory_rate(),
        100,
    )
}

fn witness_missing_rate() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 1, 8, 2, 200, 600),
        LambdaRates::unpriced(),
        100,
    )
}

fn witness_unpriced_scalar_cannot_authorize_savings() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    classify(
        CheckId::LowMeasuredMemory,
        evidence(4, 1, 8, 2, 200, 600),
        LambdaRates::unpriced(),
        100,
    )
}

fn witness_missing_observation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    classify(CheckId::LowMeasuredMemory, evidence(4, 1, 8, 2, 200, 0), resolved_memory_rate(), 100)
}

fn witness_missing_observation_with_equal_allocation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    classify(CheckId::LowMeasuredMemory, evidence(4, 4, 8, 2, 200, 0), resolved_memory_rate(), 100)
}

fn witness_scaled_numerator_overflow() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
            reveal(wlambda03::checked_waste_numerator_spec);
            reveal(wlambda03::checked_scaled_numerator_spec);
        }
    classify(
        CheckId::LowMeasuredMemory,
        evidence(2, 1, 8, 2, 2, 600),
        LambdaRates::modeled_verified_quote_for(CheckId::LowMeasuredMemory, i128::MAX),
        100,
    )
}

fn witness_invalid_threshold() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidThreshold),
{
    classify(CheckId::LowMeasuredMemory, evidence(4, 1, 8, 2, 200, 600), resolved_memory_rate(), -1)
}

} // verus!
fn main() {}
