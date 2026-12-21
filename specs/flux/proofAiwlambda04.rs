#[path = "../../crates/assessment/src/waste/wlambda04/flux_core.rs"]
mod flux_core;
#[cfg(flux)]
use flux_core::threshold_met;
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
fn lambda_threshold_admits_exact_and_positive_cost(cost: i128, threshold: i128) -> bool {
    threshold_met(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[10_000_000 > 0 && 10_000_000 >= 10_000_000]))]
fn retry_cost_at_monthly_threshold_is_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(10_000_000, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(9_999_999 > 0 && 9_999_999 >= 10_000_000)]))]
fn retry_cost_one_below_monthly_threshold_is_rejected() -> bool {
    !lambda_threshold_admits_exact_and_positive_cost(9_999_999, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[10_000_000 > 0 && 10_000_000 >= 10_000_000]))]
fn recursive_cost_at_monthly_threshold_is_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(10_000_000, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(9_999_999 > 0 && 9_999_999 >= 10_000_000)]))]
fn recursive_cost_one_below_monthly_threshold_is_rejected() -> bool {
    !lambda_threshold_admits_exact_and_positive_cost(9_999_999, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(0 > 0 && 0 >= 10_000_000)]))]
fn recursive_zero_cost_is_never_admitted() -> bool {
    !lambda_threshold_admits_exact_and_positive_cost(0, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[!(-1 > 0 && -1 >= 10_000_000)]))]
fn negative_cost_is_never_admitted() -> bool {
    !lambda_threshold_admits_exact_and_positive_cost(-1, 10_000_000)
}
