#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(end: u64, declared: u64, actual: u64) -> bool[end <= actual && declared == actual]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (end <= actual && declared == actual),
    actual < end ==> !valid,
    actual == declared && end <= declared ==> valid,
))]
pub(crate) fn stream_complete(end: u64, declared: u64, actual: u64) -> bool {
    end <= actual && declared == actual
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 8]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((count as int) <= 8),)
)]
pub(crate) fn section_count_valid(count: usize) -> bool {
    count <= 8
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(version: u8) -> bool[version == 1]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((version as int) == 1),)
)]
pub(crate) fn version_valid(version: u8) -> bool {
    version == 1
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(count: u32) -> bool[count <= 1000000]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((count as int) <= 1_000_000),)
)]
pub(crate) fn record_count_valid(count: u32) -> bool {
    count <= 1_000_000
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(length: u64) -> bool[length <= 67108864]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == ((length as int) <= 67_108_864),)
)]
pub(crate) fn section_length_valid(length: u64) -> bool {
    length <= 67_108_864
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(reserved: bool, required_bitmap: u8) -> bool[reserved && required_bitmap >= 128]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == (reserved && (required_bitmap as int) >= 128),)
)]
pub(crate) fn required_unknown_extension(reserved: bool, required_bitmap: u8) -> bool {
    reserved && required_bitmap >= 128
}

#[inline]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == ((seen & bit) != 0),))]
pub(crate) fn duplicate_seen(seen: u8, bit: u8) -> bool {
    seen & bit != 0
}

#[inline]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == ((required_bitmap & !seen) != 0),))]
pub(crate) fn missing_required(required_bitmap: u8, seen: u8) -> bool {
    required_bitmap & !seen != 0
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(offset: u64, minimum: u64) -> bool[offset >= minimum]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures valid == (offset >= minimum),)
)]
pub(crate) fn ordered(offset: u64, minimum: u64) -> bool {
    offset >= minimum
}

#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result.is_some() == (offset + length <= u64::MAX),
        result.is_some() ==> result.unwrap() == offset + length,
    )
)]
pub(crate) fn range_end(offset: u64, length: u64) -> Option<u64> {
    offset.checked_add(length)
}
