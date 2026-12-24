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
        expected_metric_samples: 720,
        observed_metric_samples: 720,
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
        expected_metric_samples: 720,
        observed_metric_samples: 720,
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
        expected_metric_samples: 720,
        observed_metric_samples: 720,
    };
    let quote = wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 };
    let rate = wlambda03::positive_supplied_rate(quote.usd_scaled_units_per_gb_second);
    assert(rate == Some(10_000i128));
    let rates = wlambda03::LambdaRates { quote: Some(quote) };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::Priced { monthly_savings: 150 });
}

exec fn witness_storage_classifier_rejects_incomplete_samples() {
    let check = wlambda03::CheckId::OverallocatedEphemeralStorage;
    let evidence = wlambda03::LambdaEvidence {
        allocated_memory_mb: 1_024,
        measured_memory_mb: 256,
        allocated_storage_mb: 10_240,
        measured_storage_mb: 2_560,
        billed_gb_seconds: 200,
        observation_seconds: 2_592_000,
        expected_metric_samples: 720,
        observed_metric_samples: 719,
    };
    let quote = wlambda03::LambdaRateQuote { check, usd_scaled_units_per_gb_second: 10_000 };
    let rates = wlambda03::LambdaRates { quote: Some(quote) };
    let result = wlambda03::classify_with_policy_lookback(check, evidence, rates);
    assert(result == wlambda03::Classification::NotAssessed(
        wlambda03::NotAssessedReason::IncompleteMetricCoverage,
    ));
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
        expected_metric_samples: 720,
        observed_metric_samples: 720,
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
            expected_metric_samples: 720,
            observed_metric_samples: 720,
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
        assert(10_240 - 2_560 == 7_680);
        assert(200 * 7_680 == 1_536_000);
        assert(1_536_000 * 10_000 == 15_360_000_000);
        assert(10_240 * 10_000 == 102_400_000);
        assert(15_360_000_000int / 102_400_000int == 150int);
        assert(production_kernel::checked_product_spec(200i128, 7_680i128) == Some(1_536_000i128));
assert(production_kernel::checked_product_spec(1_536_000i128, 10_000i128) == Some(15_360_000_000i128));
        assert(production_kernel::checked_product_spec(10_240i128, 10_000i128) == Some(102_400_000i128));
        assert((15_360_000_000int / 102_400_000int) as i128 == 150i128);
        assert(production_kernel::measured_delta_spec(200, 10_240, 2_560, 10_000) == Some(150i128)) by (compute);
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
        assert(1_024 - 256 == 768);
        assert(200 * 768 == 153_600);
        assert(153_600 * 10_055 == 1_544_448_000);
        assert(1_024 * 10_000 == 10_240_000);
        assert(1_544_448_000int / 10_240_000int == 150int);
        assert(production_kernel::measured_delta_spec(200, 1_024, 256, 10_055) == Some(150i128)) by (compute);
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
        assert(2 - 1 == 1);
        assert(200 * 1 == 200);
        assert(200 * 10_000 == 2_000_000);
        assert(2 * 10_000 == 20_000);
        assert(2_000_000int / 20_000int == 100int);
        assert(production_kernel::measured_delta_spec(200, 2, 1, 10_000) == Some(100i128)) by (compute);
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
        assert(2 - 1 == 1);
        assert(198 * 1 == 198);
        assert(198 * 10_000 == 1_980_000);
        assert(2 * 10_000 == 20_000);
        assert(1_980_000int / 20_000int == 99int);
        assert(production_kernel::measured_delta_spec(198, 2, 1, 10_000) == Some(99i128)) by (compute);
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
        assert(2 - 1 == 1);
        assert(202 * 1 == 202);
        assert(202 * 10_000 == 2_020_000);
        assert(2 * 10_000 == 20_000);
        assert(2_020_000int / 20_000int == 101int);
        assert(production_kernel::measured_delta_spec(202, 2, 1, 10_000) == Some(101i128)) by (compute);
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
        assert(production_kernel::checked_product_spec(allocated, 10_000i128) == None::<i128>);
        assert(production_kernel::measured_delta_spec(1i128, allocated, 0i128, 1i128) == None::<i128>);
    }
    let allocated = 17_014_118_346_046_923_173_168_730_371_588_411i128;
    let result = production_kernel::measured_delta(allocated, 0, 1, 1);
    assert(result == None::<i128>);
}

exec fn witness_arithmetic_overflow_rejects_delta() {
    proof! {
        reveal(production_kernel::measured_delta_spec);
        reveal(production_kernel::checked_waste_numerator_spec);
        reveal(production_kernel::checked_scaled_numerator_spec);
        reveal(production_kernel::checked_product_spec);
        assert(production_kernel::checked_product_spec(i128::MAX, 2) == None::<i128>);
        assert(production_kernel::measured_delta_spec(i128::MAX, 3, 1, 1) == None::<i128>);
    }
    let result = production_kernel::measured_delta(3, 1, i128::MAX, 1);

    assert(result == None::<i128>);
}

}
fn main() {}
