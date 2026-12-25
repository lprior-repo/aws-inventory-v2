//! Small pure gates shared by the production Lambda policies and Flux checks.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// A single observed quantity is admissible exactly when it is non-negative.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (value >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
pub fn quantity_is_nonnegative(value: i128) -> bool {
    value >= 0
}

/// Whether an observation is sufficient to flag an unused function.
/// Negative quantities are inadmissible; the lookback must meet the configured
/// minimum, and only exactly zero invocations qualifies.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (invocations == 0 && lookback_days >= 0 && lookback_days >= minimum_days),
))]
#[cfg_attr(flux, flux::sig(fn(invocations: i128, lookback_days: i128, minimum_days: i128) -> bool[
    invocations == 0 && lookback_days >= 0 && lookback_days >= minimum_days
]))]
pub fn unused_function_observation_matches(
    invocations: i128,
    lookback_days: i128,
    minimum_days: i128,
) -> bool {
    invocations == 0 && lookback_days >= 0 && lookback_days >= minimum_days
}
