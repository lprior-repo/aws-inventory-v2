#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda03.rs"]
mod wlambda03;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/waste/wlambda03/flux_core.rs"]
mod production_kernel;

#[cfg(inventory_verus)]
verus! {

exec fn witness_classifier_enforces_policy_lookback() {
    let check = wlambda03::CheckId::LowMeasuredMemory;
    let rates = wlambda03::LambdaRates {
        quote: Some(wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 }),
    };
    let evidence = wlambda03::LambdaEvidence {
        allocated_memory_mb: 4,
        measured_memory_mb: 1,
        allocated_storage_mb: 1_024,
        measured_storage_mb: 640,
        billed_gb_seconds: 200,
        observation_seconds: 2_591_999,
    };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::NotAssessed(
        wlambda03::NotAssessedReason::IncompleteLookback,
    ));
}

exec fn witness_classifier_keeps_memory_signal_unpriced_without_more_quote_inputs() {
    let check = wlambda03::CheckId::LowMeasuredMemory;
    let evidence = wlambda03::LambdaEvidence {
        allocated_memory_mb: 1_024,
        measured_memory_mb: 256,
        allocated_storage_mb: 10_240,
        measured_storage_mb: 2_560,
        billed_gb_seconds: 200,
        observation_seconds: 2_592_000,
    };
    let quote = wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 };
    let rates = wlambda03::LambdaRates { quote: Some(quote) };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::NotAssessed(
        wlambda03::NotAssessedReason::MissingDurationArchitectureQuote,
    ));
}

exec fn witness_storage_classifier_reaches_priced_result_given_rate() {
    let check = wlambda03::CheckId::OverallocatedEphemeralStorage;
    let evidence = wlambda03::LambdaEvidence {
        allocated_memory_mb: 1_024,
        measured_memory_mb: 256,
        allocated_storage_mb: 10_240,
        measured_storage_mb: 2_560,
        billed_gb_seconds: 200,
        observation_seconds: 2_592_000,
    };
    let quote = wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 };
    let rate = wlambda03::positive_supplied_rate(quote.usd_scaled_units_per_gb_second);
    assert(rate == Some(10_000i128));
    let rates = wlambda03::LambdaRates { quote: Some(quote) };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::Priced { monthly_savings: 150 });
}

exec fn witness_storage_classifier_enforces_policy_lookback() {
    let check = wlambda03::CheckId::OverallocatedEphemeralStorage;
    let rates = wlambda03::LambdaRates {
        quote: Some(wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 }),
    };
    let evidence = wlambda03::LambdaEvidence {
        allocated_memory_mb: 4,
        measured_memory_mb: 1,
        allocated_storage_mb: 1_024,
        measured_storage_mb: 640,
        billed_gb_seconds: 200,
        observation_seconds: 2_591_999,
    };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::NotAssessed(
        wlambda03::NotAssessedReason::IncompleteLookback,
    ));
}

exec fn witness_memory_signal_has_no_priced_delta() {
    let result = wlambda03::classify_with_policy_lookback(
        wlambda03::CheckId::LowMeasuredMemory,
        wlambda03::LambdaEvidence {
            allocated_memory_mb: 1_024,
            measured_memory_mb: 256,
            allocated_storage_mb: 10_240,
            measured_storage_mb: 2_560,
            billed_gb_seconds: 200,
            observation_seconds: 2_592_000,
        },
        wlambda03::LambdaRates { quote: Some(wlambda03::LambdaRateQuote {
            check: wlambda03::CheckId::LowMeasuredMemory,
            usd_scaled_units_per_gb_second: 10_000,
        }) },
    );
    assert(result == wlambda03::Classification::NotAssessed(
        wlambda03::NotAssessedReason::MissingDurationArchitectureQuote,
    ));
}

exec fn witness_storage_kernel_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
        assert(production_kernel::measured_delta_spec(200, 10_240, 2_560, 10_000) == Some(150i128));
    }
    let result = production_kernel::measured_delta(
        10_240i128,
        2_560i128,
        200i128,
        10_000i128,
    );
    assert(result == production_kernel::measured_delta_spec(200, 10_240, 2_560, 10_000));
    assert(result == Some(150i128));
}

exec fn witness_non_divisible_storage_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
    }
    let result = production_kernel::measured_delta(1_024i128, 256i128, 200i128, 10_055i128);
    assert(result == Some(150i128));
}

exec fn witness_exact_threshold_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
    }
    let result = production_kernel::measured_delta(2i128, 1i128, 200i128, 10_000i128);
    assert(result == Some(100i128));
}

exec fn witness_below_threshold_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
    }
    let result = production_kernel::measured_delta(2i128, 1i128, 198i128, 10_000i128);
    assert(result == Some(99i128));
}

exec fn witness_above_threshold_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
    }
    let result = production_kernel::measured_delta(2i128, 1i128, 202i128, 10_000i128);
    assert(result == Some(101i128));
}


exec fn witness_denominator_overflow_is_unpriced() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
        let allocated = 17_014_118_346_046_923_173_168_730_371_588_411i128;
        assert(production_kernel::checked_product_spec(allocated, 10_000i128) == None);
        assert(production_kernel::measured_delta_spec(0i128, allocated, 1i128, 1i128) == None);
    }
    let allocated = 17_014_118_346_046_923_173_168_730_371_588_411i128;
    let result = production_kernel::measured_delta(allocated, 0, 1, 1);
    assert(result == None);
}

exec fn witness_arithmetic_overflow_rejects_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
        assert(production_kernel::checked_product_spec(2, i128::MAX) == None);
        assert(production_kernel::measured_delta_spec(2, 1, i128::MAX, 0) == None);
    }
    let result = production_kernel::measured_delta(2, 1, i128::MAX, 0);

    assert(result == None);
}

}
fn main() {}
