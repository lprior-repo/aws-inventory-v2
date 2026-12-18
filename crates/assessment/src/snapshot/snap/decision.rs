#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(length: u64) -> bool[length <= 268435456]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (length <= 268435456u64),
))]
pub(crate) fn file_size_admitted(length: u64) -> bool {
    length <= 268_435_456
}

#[cfg_attr(flux, flux::sig(fn(length: u64) -> bool[length <= 67108864]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (length <= 67108864u64),
))]
pub(crate) fn section_size_admitted(length: u64) -> bool {
    length <= 67_108_864
}

#[cfg_attr(flux, flux::sig(fn(offset: u64, end: u64, file_length: u64) -> bool[offset <= end && end <= file_length]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (offset <= end && end <= file_length),
))]
fn end_admitted(offset: u64, end: u64, file_length: u64) -> bool {
    offset <= end && end <= file_length
}

#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (offset as int <= file_length as int && length as int <= file_length as int - offset as int),
))]
pub(crate) fn range_admitted(offset: u64, length: u64, file_length: u64) -> bool {
    match offset.checked_add(length) {
        Some(end) => end_admitted(offset, end, file_length),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(bitmap: u8, section_count: usize, seen: u8) -> bool[
    (bitmap == 63 && section_count == 6 && seen == 63) ||
    ((bitmap == 63 || bitmap == 127) && section_count == 7 && seen == 127)
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == ((bitmap == 63 && section_count == 6 && seen == 63)
        || ((bitmap == 63 || bitmap == 127) && section_count == 7 && seen == 127)),
))]
pub(crate) fn required_sections_admitted(bitmap: u8, section_count: usize, seen: u8) -> bool {
    (bitmap == 0x3f && section_count == 6 && seen == 0x3f)
        || ((bitmap == 0x3f || bitmap == 0x7f) && section_count == 7 && seen == 0x7f)
}

#[cfg_attr(flux, flux::sig(fn(major: u16, partition_matches: bool, catalog_matches: bool) -> bool[major == 1 && partition_matches && catalog_matches]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (major == 1u16 && partition_matches && catalog_matches),
))]
pub(crate) fn interpretation_admitted(
    major: u16,
    partition_matches: bool,
    catalog_matches: bool,
) -> bool {
    super::super::compatibility::compatible(major, partition_matches, catalog_matches)
}
