//! Flux obligations over the production arithmetic kernels used by both wother07 policies.

#[path = "../../crates/assessment/src/waste/wother07/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> i128[14])]
pub fn memorydb_policy_lookback_window() -> i128 {
    flux_core::memorydb_required_lookback_days()
}

#[flux::sig(fn() -> i128[7])]
pub fn route53_policy_lookback_window() -> i128 {
    flux_core::route53_required_lookback_days()
}

#[flux::sig(fn() -> i128[100])]
pub fn memorydb_policy_cost_threshold_cents() -> i128 {
    flux_core::memorydb_savings_threshold_cents()
}

#[flux::sig(fn() -> i128[50])]
pub fn route53_policy_cost_threshold_cents() -> i128 {
    flux_core::route53_savings_threshold_cents()
}

#[flux::sig(fn() -> i128[0])]
pub fn memorydb_idle_limit_is_zero() -> i128 {
    flux_core::memorydb_max_idle_signal()
}

#[flux::sig(fn() -> i128[0])]
pub fn route53_idle_limit_is_zero() -> i128 {
    flux_core::route53_max_idle_signal()
}
#[flux::sig(fn() -> bool[true])]
pub fn memorydb_exact_observation_window_is_sufficient() -> bool {
    flux_core::observation_window_is_sufficient(
        flux_core::memorydb_required_lookback_days(),
        flux_core::memorydb_required_lookback_days(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_adjacent_short_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(
        flux_core::memorydb_required_lookback_days() - 1,
        flux_core::memorydb_required_lookback_days(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_missing_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(-1, flux_core::memorydb_required_lookback_days())
}

#[flux::sig(fn() -> bool[true])]
pub fn route53_exact_observation_window_is_sufficient() -> bool {
    flux_core::observation_window_is_sufficient(
        flux_core::route53_required_lookback_days(),
        flux_core::route53_required_lookback_days(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn route53_adjacent_short_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(
        flux_core::route53_required_lookback_days() - 1,
        flux_core::route53_required_lookback_days(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn route53_missing_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(-1, flux_core::route53_required_lookback_days())
}

#[flux::sig(fn() -> bool[true])]
pub fn memorydb_exact_cost_threshold_is_met() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::memorydb_savings_threshold_cents(),
        flux_core::memorydb_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_adjacent_cost_below_threshold_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::memorydb_savings_threshold_cents() - 1,
        flux_core::memorydb_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn memorydb_adjacent_cost_above_threshold_is_met() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::memorydb_savings_threshold_cents() + 1,
        flux_core::memorydb_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_nonpositive_cost_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(0, flux_core::memorydb_savings_threshold_cents())
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_negative_cost_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(-1, flux_core::memorydb_savings_threshold_cents())
}

#[flux::sig(fn() -> bool[true])]
pub fn route53_exact_cost_threshold_is_met() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::route53_savings_threshold_cents(),
        flux_core::route53_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn route53_adjacent_cost_below_threshold_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::route53_savings_threshold_cents() - 1,
        flux_core::route53_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn route53_adjacent_cost_above_threshold_is_met() -> bool {
    flux_core::cost_meets_price_threshold(
        flux_core::route53_savings_threshold_cents() + 1,
        flux_core::route53_savings_threshold_cents(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn route53_nonpositive_cost_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(0, flux_core::route53_savings_threshold_cents())
}

#[flux::sig(fn() -> bool[false])]
pub fn route53_negative_cost_is_rejected() -> bool {
    flux_core::cost_meets_price_threshold(-1, flux_core::route53_savings_threshold_cents())
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_signal_is_not_negative_for_both_policies() -> bool {
    flux_core::signal_is_negative(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_signal_does_not_exceed_either_idle_limit() -> bool {
    !flux_core::signal_exceeds_max(0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn positive_signal_is_above_both_idle_limits() -> bool {
    flux_core::signal_exceeds_max(1, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_signal_is_rejected_for_both_policies() -> bool {
    flux_core::signal_is_negative(-1)
}

#[flux::sig(fn() -> bool[true])]
pub fn upper_i128_signal_exceeds_zero_idle_limit() -> bool {
    flux_core::signal_exceeds_max(i128::MAX, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn lower_i128_signal_is_negative() -> bool {
    flux_core::signal_is_negative(i128::MIN)
}

#[flux::sig(fn() -> bool[true])]
pub fn maximum_cost_meets_maximum_threshold() -> bool {
    flux_core::cost_meets_price_threshold(i128::MAX, i128::MAX)
}

#[flux::sig(fn() -> bool[false])]
pub fn minimum_cost_does_not_meet_zero_threshold() -> bool {
    flux_core::cost_meets_price_threshold(i128::MIN, 0)
}
