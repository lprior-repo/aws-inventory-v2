#[cfg(inventory_verus)]
use vstd::prelude::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParentLink {
    pub parent_scope: u32,
    pub child_scope: u32,
}

#[cfg_attr(flux, flux::sig(fn(index: u32, count: u32) -> bool[index < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (index < count),
))]
pub fn resource_index_valid(index: u32, count: u32) -> bool {
    index < count
}

#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) -> bool[parent < count && child < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (parent < count && child < count),
))]
pub fn scope_indices_valid(parent: u32, child: u32, count: u32) -> bool {
    parent < count && child < count
}
#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) -> (
    u32[parent],
    u32[child],
    bool[parent < count && child < count],
)))]
#[cfg_attr(inventory_verus, verus_spec(indices => ensures
    indices == (parent, child, parent < count && child < count),
))]
pub fn checked_scope_link_indices(parent: u32, child: u32, count: u32) -> (u32, u32, bool) {
    (parent, child, scope_indices_valid(parent, child, count))
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 5]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (code <= 5),
))]
pub fn outcome_code_valid(code: u8) -> bool {
    code <= 5
}
