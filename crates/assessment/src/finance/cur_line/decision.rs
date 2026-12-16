#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(empty: bool, bytes: usize, maximum: usize) -> bool[!empty && bytes <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (!empty && bytes <= maximum),
))]
pub(crate) fn identity_field_valid(empty: bool, bytes: usize, maximum: usize) -> bool {
    !empty && bytes <= maximum
}
