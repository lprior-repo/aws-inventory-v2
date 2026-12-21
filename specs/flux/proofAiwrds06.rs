//! Flux bindings to the exact production RDS arithmetic and decision kernels.

#[path = "../../crates/assessment/src/waste/wrds06/core.rs"]
mod core;
#[path = "../../crates/assessment/src/waste/wrds06/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_exact_threshold_is_priced() -> bool {
    core::extended_support_decision(true, true, true, 720, 60, 43_200) == (0, 43_200)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_above_threshold_is_below() -> bool {
    core::extended_support_decision(true, true, true, 720, 60, 43_201) == (1, 43_200)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_one_below_threshold_is_priced() -> bool {
    core::extended_support_decision(true, true, true, 720, 60, 43_199) == (0, 43_200)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_base_is_not_assessed() -> bool {
    core::extended_support_decision(true, false, true, 720, 60, 43_200) == (15, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_premium_is_not_assessed() -> bool {
    core::extended_support_decision(true, true, false, 720, 60, 43_200) == (16, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_ineligible_is_not_priced() -> bool {
    core::extended_support_decision(false, true, true, 720, 60, 0) == (2, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_overflow_is_not_assessed() -> bool {
    core::extended_support_decision(true, true, true, i128::MAX, 2, 1) == (19, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_negative_running_hours_are_rejected() -> bool {
    core::classify(
        0,
        Some(720),
        Some(-1),
        true,
        0,
        Some(240),
        Some(60),
        None,
        None,
        1,
    ) == (10, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_lookback_is_not_assessed() -> bool {
    core::classify(
        0,
        None,
        Some(720),
        true,
        0,
        Some(240),
        Some(60),
        None,
        None,
        1,
    ) == (13, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_missing_running_hours_is_not_assessed() -> bool {
    core::classify(
        0,
        Some(720),
        None,
        true,
        0,
        Some(240),
        Some(60),
        None,
        None,
        1,
    ) == (12, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn extended_support_running_past_window_is_rejected() -> bool {
    core::classify(
        0,
        Some(720),
        Some(721),
        true,
        0,
        Some(240),
        Some(60),
        None,
        None,
        1,
    ) == (14, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_exact_threshold_is_priced() -> bool {
    core::previous_generation_decision(1, true, true, 720, 300, 120, 129_600) == (0, 129_600)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_above_threshold_is_below() -> bool {
    core::previous_generation_decision(1, true, true, 720, 300, 120, 129_601) == (1, 129_600)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_one_below_threshold_is_priced() -> bool {
    core::previous_generation_decision(1, true, true, 720, 300, 120, 129_599) == (0, 129_600)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_previous_rate_is_not_assessed() -> bool {
    core::previous_generation_decision(1, false, true, 720, 300, 120, 129_600) == (17, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_current_rate_is_not_assessed() -> bool {
    core::previous_generation_decision(1, true, false, 720, 300, 120, 129_600) == (18, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_ineligible_is_not_priced() -> bool {
    core::previous_generation_decision(0, true, true, 720, 300, 120, 0) == (2, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_subtraction_overflow_is_not_assessed() -> bool {
    core::previous_generation_decision(1, true, true, 1, i128::MAX, i128::MIN, 1) == (19, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_negative_rate_is_rejected() -> bool {
    core::classify(
        1,
        Some(720),
        Some(720),
        false,
        1,
        None,
        None,
        Some(-1),
        Some(120),
        1,
    ) == (11, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_lookback_is_not_assessed() -> bool {
    core::classify(
        1,
        None,
        Some(720),
        false,
        1,
        None,
        None,
        Some(300),
        Some(120),
        1,
    ) == (13, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_missing_running_hours_is_not_assessed() -> bool {
    core::classify(
        1,
        Some(720),
        None,
        false,
        1,
        None,
        None,
        Some(300),
        Some(120),
        1,
    ) == (12, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn previous_generation_running_past_window_is_rejected() -> bool {
    core::classify(
        1,
        Some(720),
        Some(721),
        false,
        1,
        None,
        None,
        Some(300),
        Some(120),
        1,
    ) == (14, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_rate_conversion_preserves_instance_rate() -> bool {
    flux_core::per_instance_rate_micros(240_000_000, 2) == Some(48_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_usage_conversion_tracks_window_and_basis() -> bool {
    flux_core::quote_usage_hours_scaled(720, 2) == Some(14_400_000_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quote_amount_conversion_requires_exact_product() -> bool {
    flux_core::quote_amount_matches(240_000_000, 7_200_000_000_000, 172_800_000)
}
