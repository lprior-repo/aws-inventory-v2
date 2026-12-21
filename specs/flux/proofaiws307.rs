#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/ws307.rs"]
mod ws307;

use ws307::{joined_savings, threshold_met};

/// Re-expose the production join contract without a shadow arithmetic model.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(retained_gib: i128, rate: i128) -> Option<i128{v: v as int == retained_gib as int * rate as int}>[-((i128::MAX as int) + 1) <= retained_gib as int * rate as int && retained_gib as int * rate as int <= i128::MAX as int]))]
fn production_join(retained_gib: i128, rate: i128) -> Option<i128> {
    joined_savings(retained_gib, rate)
}

#[cfg_attr(flux, flux::sig(fn() -> i128{v: v == 60}))]
fn deployed_pricing_join() -> i128 {
    match production_join(30, 2) {
        Some(value) => value,
        None => -1,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_threshold_is_priced() -> bool {
    threshold_met(10, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn above_threshold_is_priced() -> bool {
    threshold_met(11, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn below_threshold_is_not_priced() -> bool {
    threshold_met(9, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_component_is_not_priced() -> bool {
    threshold_met(0, 10)
}
