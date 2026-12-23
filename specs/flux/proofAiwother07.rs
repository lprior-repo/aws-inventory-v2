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

#[flux::sig(fn(days: i128{days >= 0}, required_days: i128{required_days > 0}) -> bool[true])]
pub fn observation_window_helper_obligation(days: i128, required_days: i128) -> bool {
    !flux_core::observation_window_is_short(days, required_days) == (days >= required_days)
}

#[flux::sig(fn(days: i128{days >= 0}) -> bool[true])]
pub fn memorydb_observation_window_helper_obligation(days: i128) -> bool {
    observation_window_helper_obligation(days, flux_core::memorydb_required_lookback_days())
}

#[flux::sig(fn(days: i128{days >= 0}) -> bool[true])]
pub fn route53_observation_window_helper_obligation(days: i128) -> bool {
    observation_window_helper_obligation(days, flux_core::route53_required_lookback_days())
}
#[flux::sig(fn() -> bool[false])]
pub fn memorydb_adjacent_short_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(
        flux_core::memorydb_required_lookback_days() - 1,
        flux_core::memorydb_required_lookback_days(),
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn memorydb_zero_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(0, flux_core::memorydb_required_lookback_days())
}

#[flux::sig(fn() -> bool[true])]
pub fn memorydb_negative_window_is_rejected() -> bool {
    flux_core::observation_window_is_invalid(i128::MIN)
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
pub fn route53_zero_window_is_rejected() -> bool {
    flux_core::observation_window_is_sufficient(0, flux_core::route53_required_lookback_days())
}

#[flux::sig(fn() -> bool[true])]
pub fn route53_negative_window_is_rejected() -> bool {
    flux_core::observation_window_is_invalid(i128::MIN)
}

#[flux::sig(fn(cost: i128{cost >= 0}, threshold: i128{threshold > 0}) -> bool[cost > 0 && cost >= threshold])]
pub fn nonnegative_cost_threshold_obligation(cost: i128, threshold: i128) -> bool {
    flux_core::cost_meets_price_threshold(cost, threshold) == (cost > 0 && cost >= threshold)
}

#[flux::sig(fn(signal: i128{signal >= 0}, max_signal: i128{max_signal >= 0}) -> bool[signal > max_signal])]
pub fn adjacent_signal_obligation(signal: i128, max_signal: i128) -> bool {
    flux_core::signal_exceeds_max(signal, max_signal) == (signal > max_signal)
}

#[flux::sig(fn() -> bool[true])]
pub fn extreme_negative_signal_is_invalid() -> bool {
    flux_core::signal_is_negative(i128::MIN)
}

#[flux::sig(fn() -> bool[true])]
pub fn extreme_negative_window_is_invalid() -> bool {
    flux_core::observation_window_is_invalid(i128::MIN)
}
