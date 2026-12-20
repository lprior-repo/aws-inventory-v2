#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(at_80: bool, at_95: bool) -> u8[
    if at_95 { 3 } else if at_80 { 2 } else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if at_95 { 3u8 } else if at_80 { 2u8 } else { 1u8 },
    at_95 ==> result == 3u8,
))]
pub(crate) fn classify_band(at_80: bool, at_95: bool) -> u8 {
    if at_95 {
        3
    } else if at_80 {
        2
    } else {
        1
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(undefined: bool) -> bool[!undefined]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !undefined))]
pub(crate) fn denominator_is_available(undefined: bool) -> bool {
    !undefined
}
