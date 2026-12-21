//! Flux checks the exact threshold kernel used by both production Lambda cost
//! signals. Pricing and evidence admission are handled at separate boundaries.

#[path = "../../crates/assessment/src/waste/wlambda04/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
fn lambda_threshold_admits_exact_and_positive_cost(cost: i128, threshold: i128) -> bool {
    flux_core::threshold_met(cost, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn retry_cost_at_monthly_threshold_is_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(10_000_000, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn retry_cost_one_below_monthly_threshold_is_rejected() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(9_999_999, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn recursive_cost_at_monthly_threshold_is_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(10_000_000, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn recursive_cost_one_below_monthly_threshold_is_rejected() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(9_999_999, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn recursive_zero_cost_is_never_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(0, 10_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_cost_is_never_admitted() -> bool {
    lambda_threshold_admits_exact_and_positive_cost(-1, 10_000_000)
}
