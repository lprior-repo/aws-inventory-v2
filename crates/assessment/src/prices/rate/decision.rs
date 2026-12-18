#[cfg(inventory_verus)]
use vstd::prelude::{SpecOrd, verus_spec, verus_verify};

#[cfg_attr(flux, flux::sig(fn(begin: u64, end_is_infinite: bool, end: u64, tier: u64) -> bool[begin <= tier && (end_is_infinite || tier < end)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(contains => ensures
    contains == (begin <= tier && (end_is_infinite || tier < end)),
))]
pub(super) fn tier_bounds_contain(begin: u64, end_is_infinite: bool, end: u64, tier: u64) -> bool {
    if tier < begin {
        return false;
    }
    end_is_infinite || tier < end
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (local_region_matches && tier_matches),
))]
pub(super) fn local_tier_admitted(local_region_matches: bool, tier_matches: bool) -> bool {
    local_region_matches && tier_matches
}
