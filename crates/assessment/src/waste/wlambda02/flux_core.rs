#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (invocations && lookback),
))]
#[cfg_attr(flux, flux::sig(fn(invocations: bool, lookback: bool) -> bool[invocations && lookback]))]
pub fn hygiene_measurements_present(invocations: bool, lookback: bool) -> bool {
    invocations && lookback
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (references && targets && size),
))]
#[cfg_attr(flux, flux::sig(fn(references: bool, targets: bool, size: bool) -> bool[references && targets && size]))]
pub fn version_binding_measurements_present(references: bool, targets: bool, size: bool) -> bool {
    references && targets && size
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (value >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
pub fn quantity_is_nonnegative(value: i128) -> bool {
    value >= 0
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (references == 0),
))]
#[cfg_attr(flux, flux::sig(fn(references: i128) -> bool[references == 0]))]
pub fn version_has_no_references(references: i128) -> bool {
    references == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (targets == 0),
))]
#[cfg_attr(flux, flux::sig(fn(targets: i128) -> bool[targets == 0]))]
pub fn version_has_no_invocation_targets(targets: i128) -> bool {
    targets == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (size_kib >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(size_kib: i128) -> bool[size_kib >= 0]))]
pub fn version_size_is_admissible(size_kib: i128) -> bool {
    quantity_is_nonnegative(size_kib)
}
