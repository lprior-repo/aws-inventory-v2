#[path = "../../crates/assessment/src/ops/o26/band.rs"]
mod production_o26_band;

#[cfg(flux)]
use std::option::Option;

#[cfg_attr(flux, flux::sig(fn(at_80: bool) -> u8[3]))]
fn ninety_five_is_critical_even_above_eighty(at_80: bool) -> u8 {
    production_o26_band::classify_band(at_80, true)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[2]))]
fn eighty_is_high() -> u8 {
    production_o26_band::classify_band(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
fn below_eighty_is_below_watch() -> u8 {
    production_o26_band::classify_band(false, false)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u8{v: v == 95}>))]
fn critical_threshold_is_ninety_five() -> Option<u8> {
    production_o26_band::threshold_percent(3)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u8{v: v == 80}>))]
fn high_threshold_is_eighty() -> Option<u8> {
    production_o26_band::threshold_percent(2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn invalid_denominator_is_unavailable() -> bool {
    production_o26_band::denominator_is_available(true)
}
