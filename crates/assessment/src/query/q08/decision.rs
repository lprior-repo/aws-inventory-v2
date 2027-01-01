#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (length >= 2 && length <= 11),
))]
#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11]))]
#[must_use]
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
#[must_use]
pub fn starts_with_query_prefix(first_byte: u8) -> bool {
    first_byte == 81
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (name_known || is_id_selector),
))]
#[cfg_attr(flux, flux::sig(fn(name_known: bool, is_id_selector: bool) -> bool[name_known || is_id_selector]))]
#[must_use]
pub fn selector_branch_is_resolvable(name_known: bool, is_id_selector: bool) -> bool {
    name_known || is_id_selector
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !found,
))]
#[cfg_attr(flux, flux::sig(fn(found: bool) -> bool[!found]))]
#[must_use]
pub fn id_is_unknown(found: bool) -> bool {
    !found
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn id_is_unknown_spec(found: bool) -> bool {
    !found
}

}
