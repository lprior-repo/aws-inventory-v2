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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(first_byte: u8) -> bool[first_byte == 81]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (first_byte == 81),
))]
pub fn starts_with_query_prefix(first_byte: u8) -> bool {
    first_byte == b'Q'
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(name_matches: bool, is_id_selector: bool) -> bool[(name_matches || is_id_selector)]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (name_matches || is_id_selector),
))]
pub fn selector_is_resolved(name_matches: bool, is_id_selector: bool) -> bool {
    name_matches || is_id_selector
}
