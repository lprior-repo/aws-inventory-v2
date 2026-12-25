#[cfg(all(inventory_verus, not(flux)))]
use vstd::prelude::*;

#[cfg_attr(all(inventory_verus, not(flux)), verus_verify)]
#[cfg_attr(all(inventory_verus, not(flux)), verus_spec(result => ensures result == (count == threshold)))]
#[cfg_attr(flux, flux::sig(fn(count: i128, threshold: i128) -> bool[count == threshold]))]
pub(crate) fn count_at_threshold(count: i128, threshold: i128) -> bool {
    count == threshold
}
