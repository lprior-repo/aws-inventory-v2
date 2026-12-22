#[cfg(flux)]
extern crate flux_core;
#[cfg(flux)]
use std::option::Option;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn classify_band_spec(at_80: bool, at_95: bool) -> u8 {
        if at_95 { 3u8 } else if at_80 { 2u8 } else { 1u8 }
    }

    pub closed spec fn denominator_is_available_spec(undefined: bool) -> bool {
        !undefined
    }

    pub closed spec fn threshold_percent_spec(band: u8) -> Option<u8> {
        if band == 3 { Some(95u8) } else if band == 2 { Some(80u8) } else { None }
    }

    pub proof fn ninety_five_precedes_eighty(at_80: bool)
        ensures classify_band_spec(at_80, true) == 3u8
    {
    }

    pub proof fn invalid_denominator_is_unavailable(undefined: bool)
        requires undefined,
        ensures !denominator_is_available_spec(undefined)
    {
    }

    pub proof fn critical_band_has_ninety_five_threshold()
        ensures threshold_percent_spec(3u8) == Some(95u8)
    {
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_band_spec(at_80, at_95),
))]
#[cfg_attr(flux, flux::sig(fn(at_80: bool, at_95: bool) -> u8[
    if at_95 { 3 } else if at_80 { 2 } else { 1 }
]))]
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_percent_spec(band),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(band: u8{band == 2 || band == 3}) -> Option<u8{v: (band == 3 && v == 95) || (band == 2 && v == 80)}>)
)]
pub(crate) fn threshold_percent(band: u8) -> Option<u8> {
    if band == 3 {
        Some(95)
    } else if band == 2 {
        Some(80)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == denominator_is_available_spec(undefined),
))]
#[cfg_attr(flux, flux::sig(fn(undefined: bool) -> bool[!undefined]))]
pub(crate) fn denominator_is_available(undefined: bool) -> bool {
    !undefined
}
