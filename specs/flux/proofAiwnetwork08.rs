#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork08/core.rs"]
mod production_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn threshold_boundaries() -> bool {
    !production_core::meets_threshold(999, 1_000)
        && production_core::meets_threshold(1_000, 1_000)
        && production_core::meets_threshold(1_001, 1_000)
}
