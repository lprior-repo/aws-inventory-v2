#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(index: u32, count: u32) -> bool[index < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (index < count),
))]
pub(crate) fn resource_index_valid(index: u32, count: u32) -> bool {
    index < count
}

#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) -> bool[parent < count && child < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (parent < count && child < count),
))]
pub(crate) fn scope_indices_valid(parent: u32, child: u32, count: u32) -> bool {
    parent < count && child < count
}
