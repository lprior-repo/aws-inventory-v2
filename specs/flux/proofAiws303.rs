#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/ws303/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> i128{result: result == 5_000}))]
fn version_monthly_savings_is_exact() -> i128 {
    flux_core::checked_product(500, 10).unwrap()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn version_product_overflow_is_rejected() -> bool {
    flux_core::checked_product(i128::MAX, 2).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> i128{result: result == 4_000}))]
fn cold_monthly_delta_is_exact() -> i128 {
    flux_core::checked_cold_delta(400, 23, 13).unwrap()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn cold_intermediate_overflow_is_rejected() -> bool {
    flux_core::checked_cold_delta(i128::MAX, 2, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_version_count_threshold_is_flagged() -> bool {
    flux_core::at_or_above(10_000, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn one_below_version_count_threshold_is_not_flagged() -> bool {
    flux_core::at_or_above(9_999, 10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_lookback_threshold_is_flagged() -> bool {
    flux_core::at_or_above(90, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn one_below_lookback_threshold_is_not_flagged() -> bool {
    flux_core::at_or_above(89, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_positive_savings_threshold_is_priced() -> bool {
    flux_core::positive_savings_at_threshold(1_000, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn negative_cold_delta_never_becomes_savings() -> bool {
    flux_core::positive_savings_at_threshold(-1, -1)
}
