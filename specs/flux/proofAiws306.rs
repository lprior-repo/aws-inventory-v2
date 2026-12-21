//! Flux witnesses exercise scalar decisions shared with the production S3 classifier.

#[path = "../../crates/assessment/src/waste/ws306/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> bool[true])]
fn export_at_ttl_is_retained() -> bool {
    flux_core::expiry_decision(5_000, Some(5_000)) == Some(false)
}

#[flux::sig(fn() -> bool[true])]
fn export_one_millisecond_past_ttl_expires() -> bool {
    flux_core::expiry_decision(5_001, Some(5_000)) == Some(true)
}

#[flux::sig(fn() -> bool[true])]
fn missing_export_ttl_is_not_classifiable() -> bool {
    flux_core::expiry_decision(9_000, None).is_none()
}

#[flux::sig(fn() -> bool[false])]
fn missing_replica_tier_rates_are_rejected() -> bool {
    flux_core::replica_rates_present(None, Some(1))
}

#[flux::sig(fn() -> bool[false])]
fn missing_source_replica_tier_rate_is_rejected() -> bool {
    flux_core::replica_rates_present(Some(1), None)
}

#[flux::sig(fn() -> bool[false])]
fn absent_replica_tier_rates_have_no_pair() -> bool {
    flux_core::pair_rates(None, Some(1)).is_some()
}

#[flux::sig(fn() -> bool[true])]
fn replica_rate_pair_is_admitted() -> bool {
    flux_core::replica_rates_present(Some(2), Some(1))
}

#[flux::sig(fn() -> bool[true])]
fn replica_rates_at_zero_are_admissible() -> bool {
    flux_core::replica_rates_admissible(0, 1)
}

#[flux::sig(fn() -> bool[false])]
fn negative_replica_rate_is_inadmissible() -> bool {
    flux_core::replica_rates_admissible(-1, 1)
}

#[flux::sig(fn() -> bool[false])]
fn negative_source_rate_is_inadmissible() -> bool {
    flux_core::replica_rates_admissible(1, -1)
}

#[flux::sig(fn(premium: i128, threshold: i128) -> bool[premium > 0 && premium >= threshold])]
fn replica_premium_is_priced_only_at_positive_threshold(premium: i128, threshold: i128) -> bool {
    flux_core::premium_meets_threshold(premium, threshold)
}

#[flux::sig(fn() -> bool[true])]
fn replica_at_positive_threshold_is_priced() -> bool {
    replica_premium_is_priced_only_at_positive_threshold(100, 100)
}

#[flux::sig(fn() -> bool[false])]
fn replica_one_below_positive_threshold_is_not_priced() -> bool {
    replica_premium_is_priced_only_at_positive_threshold(99, 100)
}

#[flux::sig(fn() -> bool[false])]
fn zero_replica_premium_is_not_priced_at_zero_threshold() -> bool {
    replica_premium_is_priced_only_at_positive_threshold(0, 0)
}

#[flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>)]
fn replica_cost_product(left: i128, right: i128) -> Option<i128> {
    flux_core::checked_product(left, right)
}

#[flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>)]
fn replica_cost_difference(left: i128, right: i128) -> Option<i128> {
    flux_core::checked_difference(left, right)
}

#[flux::sig(fn(gib: i128, replica_rate: i128, source_rate: i128) -> Option<i128>)]
fn replica_premium_checked(gib: i128, replica_rate: i128, source_rate: i128) -> Option<i128> {
    flux_core::replica_premium(gib, replica_rate, source_rate)
}

#[flux::sig(fn() -> bool[true])]
fn ordinary_replica_premium_uses_decimal_rates() -> bool {
    replica_premium_checked(2, 10, 4) == Some(12)
}

#[flux::sig(fn() -> bool[true])]
fn replica_multiply_overflow_is_rejected() -> bool {
    replica_cost_product(i128::MAX, 2).is_none()
}

#[flux::sig(fn() -> bool[true])]
fn replica_subtract_overflow_is_rejected() -> bool {
    replica_cost_difference(i128::MAX, i128::MIN).is_none()
}

#[flux::sig(fn() -> bool[true])]
fn replica_premium_overflow_is_not_a_priced_amount() -> bool {
    replica_premium_checked(i128::MAX, 2, 0).is_none()
}

#[flux::sig(fn() -> bool[true])]
fn maximum_i128_premium_threshold_is_comparable_without_overflow() -> bool {
    flux_core::premium_meets_threshold(i128::MAX, i128::MAX)
}

#[flux::sig(fn() -> bool[false])]
fn i128_minimum_premium_does_not_pass_minimum_threshold() -> bool {
    flux_core::premium_meets_threshold(i128::MIN, i128::MIN)
}

#[flux::sig(
    fn(dollars: u64) -> Option<u64[dollars * flux_core::USD_MICROS_PER_DOLLAR]>[
        dollars <= u64::MAX / flux_core::USD_MICROS_PER_DOLLAR
    ]
)]
fn production_usd_conversion_is_checked(dollars: u64) -> Option<u64> {
    flux_core::whole_usd_to_micros(dollars)
}

#[flux::sig(fn() -> bool[true])]
fn largest_safe_usd_conversion_has_exact_value() -> bool {
    production_usd_conversion_is_checked(u64::MAX / flux_core::USD_MICROS_PER_DOLLAR)
        == Some((u64::MAX / flux_core::USD_MICROS_PER_DOLLAR) * flux_core::USD_MICROS_PER_DOLLAR)
}

#[flux::sig(fn() -> bool[true])]
fn first_overflowing_usd_conversion_is_rejected() -> bool {
    production_usd_conversion_is_checked(u64::MAX / flux_core::USD_MICROS_PER_DOLLAR + 1).is_none()
}
