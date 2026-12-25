#[path = "../../crates/assessment/src/waste/wlambda04/flux_core.rs"]
mod flux_core;
#[cfg(flux)]
use flux_core::savings_positive;

#[cfg_attr(flux, flux::sig(fn(cost: i128) -> bool[cost > 0]))]
fn positive_cost_is_admitted(cost: i128) -> bool {
    savings_positive(cost)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[1 > 0]))]
fn one_micro_window_cost_is_admitted() -> bool {
    positive_cost_is_admitted(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(0 > 0)]))]
fn zero_window_cost_is_never_admitted() -> bool {
    !positive_cost_is_admitted(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(-1 > 0)]))]
fn negative_window_cost_is_never_admitted() -> bool {
    !positive_cost_is_admitted(-1)
}
