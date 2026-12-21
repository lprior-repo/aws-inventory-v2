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

#[flux::sig(fn(
    duration: i128{duration >= 0},
    share: i128{share >= 0 && share <= 10_000 && duration * share <= i128::MAX},
    x86: i128{x86 >= 0},
    arm: i128{arm >= 0
        && i128::MIN <= (duration * share) * (x86 - arm)
        && (duration * share) * (x86 - arm) <= i128::MAX}
) -> Option<i128[
    if duration * share * (x86 - arm) >= 0 {
        duration * share * (x86 - arm) / 10_000
    } else {
        0 - ((0 - (duration * share * (x86 - arm))) / 10_000)
    }
]>[true])]
pub fn architecture_delta_production(
    duration: i128,
    share: i128,
    x86: i128,
    arm: i128,
) -> Option<i128> {
    lambda_flux_core::architecture_delta_micros(duration, share, x86, arm)
}

/// Rust signed division truncates toward zero; SMT division of a negative
/// numerator must not turn the production `-1 / 10_000 == 0` result into `-1`.
#[flux::sig(fn() -> bool[true])]
pub fn negative_fraction_truncates_toward_zero() -> bool {
    match architecture_delta_production(1, 1, 0, 1) {
        Some(value) => value == 0,
        None => false,
    }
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
