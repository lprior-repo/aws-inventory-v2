#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(offset: u64, end: u64, minimum: u64, file_length: u64) -> bool[minimum <= offset && offset <= end && end <= file_length]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (minimum <= offset && offset <= end && end <= file_length),
))]
pub(crate) fn range_valid(offset: u64, end: u64, minimum: u64, file_length: u64) -> bool {
    minimum <= offset && offset <= end && end <= file_length
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (offset + length <= u64::MAX),
    result.is_some() ==> result.unwrap() == offset + length,
))]
pub(crate) fn range_end(offset: u64, length: u64) -> Option<u64> {
    offset.checked_add(length)
}
#[cfg_attr(flux, flux::sig(fn(end: u64, next: u64) -> bool[end == next]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (end == next),
))]
pub(crate) fn adjacent(end: u64, next: u64) -> bool {
    end == next
}
