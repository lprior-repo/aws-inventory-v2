#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wlambda05/flux_core.rs"]
mod lambda_flux_core;

#[flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})]
pub fn architecture_share_policy(share: i128) -> bool {
    lambda_flux_core::architecture_share_valid(share)
}

#[flux::sig(fn(age: i128, threshold: i128, retention: i128) -> bool{eligible: eligible == (age >= threshold && age >= retention)})]
pub fn alias_age_policy(age: i128, threshold: i128, retention: i128) -> bool {
    lambda_flux_core::alias_retention_satisfied(age, threshold, retention)
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_fraction_truncates_toward_zero() -> bool {
    lambda_flux_core::truncated_micros(-9_999) == 0
        && lambda_flux_core::truncated_micros(-10_000) == -1
}

#[flux::sig(fn() -> bool[true])]
pub fn deployed_architecture_price_delta() -> bool {
    lambda_flux_core::truncated_micros(200_i128 * 10_000 * (3 - 2)) == 200
}

#[flux::sig(fn() -> Option<i128>)]
pub fn checked_product_of_deployed_rates() -> Option<i128> {
    lambda_flux_core::checked_product(200, 10_000)
}

#[flux::sig(fn() -> Option<i128>)]
pub fn checked_price_spread_of_deployed_rates() -> Option<i128> {
    lambda_flux_core::checked_difference(3, 2)
}
#[flux::sig(fn() -> bool[true])]
pub fn shares_at_both_bounds_are_admitted() -> bool {
    architecture_share_policy(0) && architecture_share_policy(10_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn share_above_basis_point_scale_is_rejected() -> bool {
    architecture_share_policy(10_001)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_and_adjacent_retention_boundaries() -> bool {
    alias_age_policy(30, 30, 30) && !alias_age_policy(29, 30, 30) && !alias_age_policy(30, 30, 31)
}
