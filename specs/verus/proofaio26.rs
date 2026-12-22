#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/ops/o26/band.rs"]
mod production_o26_band;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use production_o26_band::{
        classify_band,
        classify_band_spec,
        denominator_is_available,
    };

    fn public_threshold_band(at_80: bool, at_95: bool) -> (band: u8)
        ensures band == classify_band_spec(at_80, at_95),
    {
        classify_band(at_80, at_95)
    }

    fn invalid_denominator_cannot_be_available(undefined: bool) -> (available: bool)
        requires undefined,
        ensures !available,
    {
        denominator_is_available(undefined)
    }
}
