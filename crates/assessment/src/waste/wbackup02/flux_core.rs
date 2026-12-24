#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) fn expiry_threshold_reached(days: i128, threshold: i128) -> (result: bool)
        ensures result == (days >= threshold),
    {
        days >= threshold
    }

    pub(crate) fn policy_threshold_is_fixed(configured: i128, expected: i128) -> (result: bool)
        ensures result == (configured == expected),
    {
        configured == expected
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(days: i128, threshold: i128) -> bool{result: result == (days >= threshold)}))]
pub(crate) fn expiry_threshold_reached(days: i128, threshold: i128) -> bool {
    days >= threshold
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(configured: i128, expected: i128) -> bool{result: result == (configured == expected)}))]
pub(crate) fn policy_threshold_is_fixed(configured: i128, expected: i128) -> bool {
    configured == expected
}
