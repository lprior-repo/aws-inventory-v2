//! Small pure gates shared by the production Lambda policies and Flux checks.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Whether both required hygiene measurements are present.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (invocations.is_some() && lookback_days.is_some()),
))]
#[cfg_attr(flux, flux::sig(fn(invocations: Option<i128>, lookback_days: Option<i128>) -> bool[
    invocations.is_some() && lookback_days.is_some()
]))]
pub fn hygiene_measurements_present(
    invocations: Option<i128>,
    lookback_days: Option<i128>,
) -> bool {
    invocations.is_some() && lookback_days.is_some()
}

/// Whether required version reference and invocation-target measurements are present.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (references.is_some() && targets.is_some() && size_kib.is_some()),
))]
#[cfg_attr(flux, flux::sig(fn(references: Option<i128>, targets: Option<i128>, size_kib: Option<i128>) -> bool[
    references.is_some() && targets.is_some() && size_kib.is_some()
]))]
pub fn version_measurements_present(
    references: Option<i128>,
    targets: Option<i128>,
    size_kib: Option<i128>,
) -> bool {
    references.is_some() && targets.is_some() && size_kib.is_some()
}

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

/// Negative reference counts are rejected by the caller; exactly zero aliases
/// is the only version-reference state eligible for further assessment.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (references == 0),
))]
#[cfg_attr(flux, flux::sig(fn(references: i128) -> bool[references == 0]))]
pub fn version_has_no_references(references: i128) -> bool {
    references == 0
}

/// A version size is an admissible non-negative KiB quantity.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (size_kib >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(size_kib: i128) -> bool[size_kib >= 0]))]
pub fn version_size_is_admissible(size_kib: i128) -> bool {
    quantity_is_nonnegative(size_kib)
}
