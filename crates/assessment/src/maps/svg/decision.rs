#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(scalar: u32) -> u8[if scalar == 38 { 1 } else if scalar == 60 { 2 } else if scalar == 62 { 3 } else if scalar == 34 { 4 } else if scalar == 39 { 5 } else { 0 }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == if scalar == 38 { 1u8 } else if scalar == 60 { 2u8 } else if scalar == 62 { 3u8 } else if scalar == 34 { 4u8 } else if scalar == 39 { 5u8 } else { 0u8 })
)]
pub(super) const fn markup_escape_action(scalar: u32) -> u8 {
    if scalar == 38 {
        1
    } else if scalar == 60 {
        2
    } else if scalar == 62 {
        3
    } else if scalar == 34 {
        4
    } else if scalar == 39 {
        5
    } else {
        0
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(scalar: u32) -> bool[scalar == 9 || scalar == 10 || scalar == 13 || (32 <= scalar && scalar <= 55295) || (57344 <= scalar && scalar <= 65533) || (65536 <= scalar && scalar <= 1114111)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (scalar == 9 || scalar == 10 || scalar == 13 || (32 <= scalar && scalar <= 55295) || (57344 <= scalar && scalar <= 65533) || (65536 <= scalar && scalar <= 1114111)))
)]
pub(super) const fn xml_character_allowed(scalar: u32) -> bool {
    scalar == 9
        || scalar == 10
        || scalar == 13
        || (scalar >= 0x20 && scalar <= 0xD7FF)
        || (scalar >= 0xE000 && scalar <= 0xFFFD)
        || (scalar >= 0x10000 && scalar <= 0x10FFFF)
}

#[cfg_attr(
    flux,
    flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(accepted => ensures accepted == (actual <= limit))
)]
pub(super) const fn within_limit(actual: usize, limit: usize) -> bool {
    actual <= limit
}

#[cfg_attr(
    flux,
    flux::sig(fn(index: usize) -> usize[index])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(ordinal => ensures ordinal == index))]
pub(super) const fn element_ordinal(index: usize) -> usize {
    index
}

#[cfg_attr(
    flux,
    flux::sig(fn(requested: usize, maximum: usize) -> usize{value: value <= maximum})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(value => ensures value <= maximum && value == if requested < maximum { requested } else { maximum })
)]
pub(super) const fn bounded_limit(requested: usize, maximum: usize) -> usize {
    if requested < maximum {
        requested
    } else {
        maximum
    }
}
