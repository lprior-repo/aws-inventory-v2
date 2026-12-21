//! Flux checks bind directly to ws303's production arithmetic core.
#![cfg_attr(flux, feature(register_tool))]
#![register_tool(flux)]

#[path = "../../crates/assessment/src/waste/ws303/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[5_000]>))]
fn exact_noncurrent_monthly_savings() -> Option<i128[5_000]> {
    flux_core::checked_product(500, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[None]>))]
fn unbounded_version_product_overflow_is_rejected() -> Option<i128> {
    flux_core::checked_product(i128::MAX, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[4_000]>))]
fn exact_cold_monthly_delta() -> Option<i128[4_000]> {
    flux_core::checked_cold_delta(400, 23, 13)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[None]>))]
fn cold_standard_intermediate_overflow_is_rejected() -> Option<i128> {
    flux_core::checked_cold_delta(i128::MAX, 2, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_version_count_threshold_is_flagged() -> bool {
    flux_core::at_or_above(10_000, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_below_cold_lookback_is_not_flagged() -> bool {
    flux_core::at_or_above(89, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_positive_savings_threshold_is_priced() -> bool {
    flux_core::positive_savings_at_threshold(1_000, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_cold_delta_never_becomes_savings() -> bool {
    flux_core::positive_savings_at_threshold(-1, -1)
}
