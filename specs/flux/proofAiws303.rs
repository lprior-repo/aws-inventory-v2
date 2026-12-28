#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/ws303/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[cfg_attr(flux, flux::sig(fn() -> i128{result: result == 5_000}))]
fn version_monthly_savings_is_exact() -> i128 {
    flux_core::checked_product(500, 10).unwrap()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn version_product_overflow_is_rejected() -> bool {
    flux_core::checked_product(i128::MAX, 2).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn exact_version_growth_threshold_does_not_flag() -> bool {
    !flux_core::strictly_above(1_000, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == true}))]
fn growth_above_threshold_flags() -> bool {
    flux_core::strictly_above(1_001, 1_000)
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
    micros::meets_threshold(1_000, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{result: result == false}))]
fn negative_cold_delta_never_becomes_savings() -> bool {
    micros::meets_threshold(-1, -1)
}
