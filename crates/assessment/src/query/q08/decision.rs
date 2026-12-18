#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (length >= 2 && length <= 11),
))]
#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11]))]
pub fn query_id_length_is_bounded(length: usize) -> bool {
    if length < 2 {
        return false;
    }
    length <= 11
}
