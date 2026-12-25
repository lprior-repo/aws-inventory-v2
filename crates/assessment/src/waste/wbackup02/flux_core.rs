#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool{result: result == (days >= threshold)}))]
pub(crate) fn expiry_threshold_reached(days: i128, threshold: i128) -> bool {
    days >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (configured == expected)))]
#[cfg_attr(flux, flux::sig(fn(configured: i128, expected: i128) -> bool{result: result == (configured == expected)}))]
pub(crate) fn policy_threshold_is_fixed(configured: i128, expected: i128) -> bool {
    configured == expected
}
