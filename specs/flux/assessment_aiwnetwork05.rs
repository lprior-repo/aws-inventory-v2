#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
pub mod wnetwork05;

#[flux::sig(fn(amount: u64) -> bool[amount >= 1000000])]
pub fn production_threshold(amount: u64) -> bool {
    wnetwork05::threshold_met(amount)
}

#[flux::sig(fn() -> bool[false])]
pub fn below_threshold_is_rejected() -> bool {
    wnetwork05::threshold_met(999_999)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn above_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_001)
}

