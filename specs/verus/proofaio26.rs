#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/ops/o26/decision.rs"]
mod production_o26_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn proof_classifier_95_precedes_80(at_80: bool) -> (out: u8)
        ensures out == 3,
    {
        production_o26_decision::classify_band(at_80, true)
    }

    fn proof_invalid_denominator_unavailable()
        -> (out: bool)
        ensures !out,
    {
        production_o26_decision::denominator_is_available(false)
    }
}
