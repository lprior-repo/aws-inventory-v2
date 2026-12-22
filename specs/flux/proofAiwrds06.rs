#[path = "../../crates/assessment/src/waste/wrds06/core.rs"]
mod core;
#[path = "../../crates/assessment/src/waste/wrds06/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_exact_threshold_is_priced() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 60, 43_200);
    assert!(result.0 == 0);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_above_threshold_is_below() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 60, 43_201);
    assert!(result.0 == 1);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_below_threshold_is_priced() -> bool {
    let result = core::extended_support_decision(true, true, true, 720, 60, 43_199);
    assert!(result.0 == 0);
    assert!(result.1 == 43_200);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_base_is_not_assessed() -> bool {
    let result = core::extended_support_decision(true, false, true, 720, 60, 43_200);
    assert!(result.0 == 15);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_premium_is_not_assessed() -> bool {
    let result = core::extended_support_decision(true, true, false, 720, 60, 43_200);
    assert!(result.0 == 16);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_ineligible_is_not_priced() -> bool {
    let result = core::extended_support_decision(false, true, true, 720, 60, 0);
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
    let result = core::classify_values(
        0, true, 720, true, -1, true, 0, true, 240, true, 60, false, 0, false, 0, 1,
    );
    assert!(result.0 == 10);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_lookback_is_not_assessed() -> bool {
    let result = core::classify_values(
        0, false, 0, true, 720, true, 0, true, 240, true, 60, false, 0, false, 0, 1,
    );
    assert!(result.0 == 13);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_running_hours_is_not_assessed() -> bool {
    let result = core::classify_values(
        0, true, 720, false, 0, true, 0, true, 240, true, 60, false, 0, false, 0, 1,
    );
    assert!(result.0 == 12);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_running_past_window_is_rejected() -> bool {
    let result = core::classify_values(
        0, true, 720, true, 721, true, 0, true, 240, true, 60, false, 0, false, 0, 1,
    );
    assert!(result.0 == 14);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_exact_threshold_is_priced() -> bool {
    let result = core::previous_generation_decision(1, true, true, 720, 300, 120, 129_600);
    assert!(result.0 == 0);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_above_threshold_is_below() -> bool {
    let result = core::previous_generation_decision(1, true, true, 720, 300, 120, 129_601);
    assert!(result.0 == 1);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_below_threshold_is_priced() -> bool {
    let result = core::previous_generation_decision(1, true, true, 720, 300, 120, 129_599);
    assert!(result.0 == 0);
    assert!(result.1 == 129_600);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_previous_rate_is_not_assessed() -> bool {
    let result = core::previous_generation_decision(1, false, true, 720, 300, 120, 129_600);
    assert!(result.0 == 17);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_current_rate_is_not_assessed() -> bool {
    let result = core::previous_generation_decision(1, true, false, 720, 300, 120, 129_600);
    assert!(result.0 == 18);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_ineligible_is_not_priced() -> bool {
    let result = core::previous_generation_decision(0, true, true, 720, 300, 120, 0);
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
    let result = core::classify_values(
        1, true, 720, true, 720, false, 1, false, 0, false, 0, true, -1, true, 120, 1,
    );
    assert!(result.0 == 11);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_lookback_is_not_assessed() -> bool {
    let result = core::classify_values(
        1, false, 0, true, 720, false, 1, false, 0, false, 0, true, 300, true, 120, 1,
    );
    assert!(result.0 == 13);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_running_hours_is_not_assessed() -> bool {
    let result = core::classify_values(
        1, true, 720, false, 0, false, 1, false, 0, false, 0, true, 300, true, 120, 1,
    );
    assert!(result.0 == 12);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_running_past_window_is_rejected() -> bool {
    let result = core::classify_values(
        1, true, 720, true, 721, false, 1, false, 0, false, 0, true, 300, true, 120, 1,
    );
    assert!(result.0 == 14);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_negative_running_hours_are_rejected() -> bool {
    let result = core::classify_values(
        1, true, 720, true, -1, false, 1, false, 0, false, 0, true, 300, true, 120, 1,
    );
    assert!(result.0 == 10);
    assert!(result.1 == 0);
    true
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_rate_conversion_preserves_instance_rate() -> bool {
    let result = flux_core::per_instance_rate_micros(240_000_000, 2);
    assert!(result == Some(48_000));
    true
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
