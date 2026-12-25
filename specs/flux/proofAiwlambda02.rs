//! Flux obligations for the two Lambda waste-policy IDs.

#[path = "../../crates/assessment/src/waste/wlambda02/flux_core.rs"]
mod production;

/// Hygiene requires at least a 90-day complete lookback.
const HYGIENE_MIN_LOOKBACK_DAYS: i128 = 90;

// Universal contracts invoke the exact source file consumed by production,
// with no bounded input assumptions.
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
fn production_quantity_gate_is_exact(value: i128) -> bool {
    production::quantity_is_nonnegative(value)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128, lookback: i128, minimum: i128) -> bool[
    invocations == 0 && lookback >= 0 && lookback >= minimum
]))]
fn production_hygiene_gate_is_exact(invocations: i128, lookback: i128, minimum: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, minimum)
}

// Exact minimum-lookback boundary: the 90-day lookback flags, one day short does not.
#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == HYGIENE_MIN_LOOKBACK_DAYS}) -> bool[true]))]
fn zero_invocations_at_minimum_lookback_flags(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(
        invocations,
        lookback,
        HYGIENE_MIN_LOOKBACK_DAYS,
    )
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == HYGIENE_MIN_LOOKBACK_DAYS - 1}) -> bool[false]))]
fn one_day_short_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(
        invocations,
        lookback,
        HYGIENE_MIN_LOOKBACK_DAYS,
    )
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 1}, lookback: i128{v: v >= HYGIENE_MIN_LOOKBACK_DAYS}) -> bool[false]))]
fn active_function_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(
        invocations,
        lookback,
        HYGIENE_MIN_LOOKBACK_DAYS,
    )
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == -1}, lookback: i128{v: v >= HYGIENE_MIN_LOOKBACK_DAYS}) -> bool[false]))]
fn negative_invocation_quantity_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(
        invocations,
        lookback,
        HYGIENE_MIN_LOOKBACK_DAYS,
    )
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == -1}) -> bool[false]))]
fn negative_lookback_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(
        invocations,
        lookback,
        HYGIENE_MIN_LOOKBACK_DAYS,
    )
}
