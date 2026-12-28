#[path = "../../crates/assessment/src/waste/wrds06/core.rs"]
mod core;
#[path = "../../crates/assessment/src/waste/wrds06/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

macro_rules! classification_input {
    ($check:expr, $has_lookback:expr, $lookback_hours:expr, $has_running:expr, $running_hours:expr, $extended:expr, $generation:expr, $has_base:expr, $base_rate:expr, $has_premium:expr, $premium_rate:expr, $has_previous:expr, $previous_rate:expr, $has_current:expr, $current_rate:expr, $threshold:expr) => {
        ClassificationInput {
            check: $check,
            has_lookback: $has_lookback,
            lookback_hours: $lookback_hours,
            has_running: $has_running,
            running_hours: $running_hours,
            extended: $extended,
            generation: $generation,
            has_base: $has_base,
            base_rate: $base_rate,
            has_premium: $has_premium,
            premium_rate: $premium_rate,
            has_previous: $has_previous,
            previous_rate: $previous_rate,
            has_current: $has_current,
            current_rate: $current_rate,
            threshold: $threshold,
        }
    };
}
use core::ClassificationInput;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_exact_threshold_is_priced() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 600_000, 43_200);
    assert!(result.0 == 0);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_above_threshold_is_below() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 600_000, 43_201);
    assert!(result.0 == 1);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_below_threshold_is_priced() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 600_000, 43_199);
    assert!(result.0 == 0);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_base_is_not_assessed() -> bool {
    let result = core::extended_support_decision(true, false, true, 720, 600_000, 43_200);
    assert!(result.0 == 15);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_premium_is_not_assessed() -> bool {
    let result = core::extended_support_decision(true, true, false, 720, 600_000, 43_200);
    assert!(result.0 == 16);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_ineligible_is_not_priced() -> bool {
    let result = core::extended_support_decision(false, true, true, 720, 600_000, 0);
    assert!(result.0 == 2);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_overflow_is_not_assessed() -> bool {
    let result = core::extended_support_decision(true, true, true, i128::MAX, 2, 1);
    assert!(result.0 == 19);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_negative_running_hours_are_rejected() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 0,
        has_lookback: true,
        lookback_hours: 720,
        has_running: true,
        running_hours: -1,
        extended: true,
        generation: 0,
        has_base: true,
        base_rate: 2_400_000,
        has_premium: true,
        premium_rate: 600_000,
        has_previous: false,
        previous_rate: 0,
        has_current: false,
        current_rate: 0,
        threshold: 1,
    });
    assert!(result.0 == 10);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_lookback_is_not_assessed() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 0,
        has_lookback: false,
        lookback_hours: 0,
        has_running: true,
        running_hours: 720,
        extended: true,
        generation: 0,
        has_base: true,
        base_rate: 2_400_000,
        has_premium: true,
        premium_rate: 600_000,
        has_previous: false,
        previous_rate: 0,
        has_current: false,
        current_rate: 0,
        threshold: 1,
    });
    assert!(result.0 == 13);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_running_hours_is_not_assessed() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 0,
        has_lookback: true,
        lookback_hours: 720,
        has_running: false,
        running_hours: 0,
        extended: true,
        generation: 0,
        has_base: true,
        base_rate: 2_400_000,
        has_premium: true,
        premium_rate: 600_000,
        has_previous: false,
        previous_rate: 0,
        has_current: false,
        current_rate: 0,
        threshold: 1,
    });
    assert!(result.0 == 12);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_running_past_window_is_rejected() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 0,
        has_lookback: true,
        lookback_hours: 720,
        has_running: true,
        running_hours: 721,
        extended: true,
        generation: 0,
        has_base: true,
        base_rate: 2_400_000,
        has_premium: true,
        premium_rate: 600_000,
        has_previous: false,
        previous_rate: 0,
        has_current: false,
        current_rate: 0,
        threshold: 1,
    });
    assert!(result.0 == 14);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_exact_threshold_is_priced() -> bool {
    let result =
        core::previous_generation_decision(1, true, true, 720, 3_000_000, 1_200_000, 129_600);
    assert!(result.0 == 0);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_above_threshold_is_below() -> bool {
    let result =
        core::previous_generation_decision(1, true, true, 720, 3_000_000, 1_200_000, 129_601);
    assert!(result.0 == 1);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_below_threshold_is_priced() -> bool {
    let result =
        core::previous_generation_decision(1, true, true, 720, 3_000_000, 1_200_000, 129_599);
    assert!(result.0 == 0);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_previous_rate_is_not_assessed() -> bool {
    let result =
        core::previous_generation_decision(1, false, true, 720, 3_000_000, 1_200_000, 129_600);
    assert!(result.0 == 17);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_current_rate_is_not_assessed() -> bool {
    let result =
        core::previous_generation_decision(1, true, false, 720, 3_000_000, 1_200_000, 129_600);
    assert!(result.0 == 18);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_ineligible_is_not_priced() -> bool {
    let result = core::previous_generation_decision(0, true, true, 720, 3_000_000, 1_200_000, 0);
    assert!(result.0 == 2);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_subtraction_overflow_is_not_assessed() -> bool {
    let result = core::previous_generation_decision(1, true, true, 1, i128::MAX, i128::MIN, 1);
    assert!(result.0 == 19);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_negative_rate_is_rejected() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 1,
        has_lookback: true,
        lookback_hours: 720,
        has_running: true,
        running_hours: 720,
        extended: false,
        generation: 1,
        has_base: false,
        base_rate: 0,
        has_premium: false,
        premium_rate: 0,
        has_previous: true,
        previous_rate: -1,
        has_current: true,
        current_rate: 1_200_000,
        threshold: 1,
    });
    assert!(result.0 == 11);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_lookback_is_not_assessed() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 1,
        has_lookback: false,
        lookback_hours: 0,
        has_running: true,
        running_hours: 720,
        extended: false,
        generation: 1,
        has_base: false,
        base_rate: 0,
        has_premium: false,
        premium_rate: 0,
        has_previous: true,
        previous_rate: 3_000_000,
        has_current: true,
        current_rate: 1_200_000,
        threshold: 1,
    });
    assert!(result.0 == 13);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_running_hours_is_not_assessed() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 1,
        has_lookback: true,
        lookback_hours: 720,
        has_running: false,
        running_hours: 0,
        extended: false,
        generation: 1,
        has_base: false,
        base_rate: 0,
        has_premium: false,
        premium_rate: 0,
        has_previous: true,
        previous_rate: 3_000_000,
        has_current: true,
        current_rate: 1_200_000,
        threshold: 1,
    });
    assert!(result.0 == 12);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_running_past_window_is_rejected() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 1,
        has_lookback: true,
        lookback_hours: 720,
        has_running: true,
        running_hours: 721,
        extended: false,
        generation: 1,
        has_base: false,
        base_rate: 0,
        has_premium: false,
        premium_rate: 0,
        has_previous: true,
        previous_rate: 3_000_000,
        has_current: true,
        current_rate: 1_200_000,
        threshold: 1,
    });
    assert!(result.0 == 14);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_negative_running_hours_are_rejected() -> bool {
    let result = core::classify_values(ClassificationInput {
        check: 1,
        has_lookback: true,
        lookback_hours: 720,
        has_running: true,
        running_hours: -1,
        extended: false,
        generation: 1,
        has_base: false,
        base_rate: 0,
        has_premium: false,
        premium_rate: 0,
        has_previous: true,
        previous_rate: 3_000_000,
        has_current: true,
        current_rate: 1_200_000,
        threshold: 1,
    });
    assert!(result.0 == 10);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_rate_conversion_preserves_instance_rate() -> bool {
    let result = flux_core::per_instance_rate_scaled(240_000_000, 2);
    assert!(result == Some(480_000_000));
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fractional_micro_rate_is_priced_and_truncated_once() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 10_123_456_789, 10);
    assert!(result.0 == 0);
    assert!(result.1 == 728_888_888);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn truncated_micros_boundaries() -> bool {
    flux_core::truncated_micros(7_288_888_888_080) == 728_888_888
        && flux_core::truncated_micros(9_999) == 0
        && flux_core::truncated_micros(10_000) == 1
        && flux_core::truncated_micros(-9_999) == 0
        && flux_core::truncated_micros(-10_000) == -1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_usage_conversion_tracks_window_and_basis() -> bool {
    let result = flux_core::quote_usage_hours_scaled(720, 2);
    assert!(result == Some(14_400_000_000_000));
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_amount_conversion_requires_exact_product() -> bool {
    let result = flux_core::quote_amount_matches(240_000_000, 7_200_000_000_000, 172_800_000);
    assert!(result);
    true
}
