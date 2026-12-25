//! Small arithmetic kernels shared by the production assessment path and Flux.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(unused: i128, deployed: i128) -> bool[unused >= 0 && unused <= deployed])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (unused >= 0 && unused <= deployed)))]
pub(super) fn measurement_quantity_admissible(unused: i128, deployed: i128) -> bool {
    unused >= 0 && unused <= deployed
}

#[cfg_attr(
    flux,
    flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cost > 0 && cost >= threshold)))]
pub(super) fn positive_cost_meets_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(
    flux,
    flux::sig(fn(is_opensearch_hours: bool, is_efs_throughput_month: bool, scaled_quantity: i128) -> bool[(is_opensearch_hours && scaled_quantity == 7_300_000_000_000) || (is_efs_throughput_month && scaled_quantity == 10_000_000_000)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ((is_opensearch_hours && scaled_quantity == 7_300_000_000_000) || (is_efs_throughput_month && scaled_quantity == 10_000_000_000))))]
pub(super) fn quote_usage_quantity_matches(
    is_opensearch_hours: bool,
    is_efs_throughput_month: bool,
    scaled_quantity: i128,
) -> bool {
    (is_opensearch_hours && scaled_quantity == 7_300_000_000_000)
        || (is_efs_throughput_month && scaled_quantity == 10_000_000_000)
}

#[cfg_attr(
    flux,
    flux::sig(fn(lookback_days: i128, minimum_days: i128) -> bool[lookback_days >= minimum_days])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback_days >= minimum_days)))]
pub(super) fn lookback_is_sufficient(lookback_days: i128, minimum_days: i128) -> bool {
    lookback_days >= minimum_days
}

#[cfg_attr(flux, flux::sig(fn(exclusions_applied: bool) -> bool[!exclusions_applied]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !exclusions_applied))]
pub(super) fn measurement_exclusions_admissible(exclusions_applied: bool) -> bool {
    !exclusions_applied
}

#[cfg_attr(
    flux,
    flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount >= 0 && scaled_amount % 10_000 == 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scaled_amount >= 0 && scaled_amount % 10_000 == 0)))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(exact_scaled_amount_view))]
pub(super) fn scaled_amount_has_exact_micros(scaled_amount: i128) -> bool {
    scaled_amount >= 0 && scaled_amount % 10_000 == 0
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn exact_scaled_amount_view(scaled_amount: i128) -> bool {
        scaled_amount >= 0 && scaled_amount % 10_000 == 0
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(scaled_amount: i128{scaled_amount >= 0 && scaled_amount % 10_000 == 0}) -> i128{micros: micros == scaled_amount / 10_000 && micros * 10_000 == scaled_amount})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires scaled_amount >= 0 && scaled_amount % 10_000 == 0, ensures result == scaled_amount / 10_000 && result * 10_000 == scaled_amount))]
pub(super) fn exact_micros_from_scaled_amount(scaled_amount: i128) -> i128 {
    scaled_amount / 10_000
}
