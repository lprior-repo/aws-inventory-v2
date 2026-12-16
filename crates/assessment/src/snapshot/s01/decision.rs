#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(offset: u64, length: u64, minimum: u64, file_length: u64) -> bool[offset >= minimum && offset <= file_length && length <= file_length - offset]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (offset >= minimum && offset <= file_length && length <= file_length - offset),
))]
pub(super) fn range_valid(offset: u64, length: u64, minimum: u64, file_length: u64) -> bool {
    offset >= minimum
        && offset <= file_length
        && offset.checked_add(length).is_some_and(|end| end <= file_length)
}
