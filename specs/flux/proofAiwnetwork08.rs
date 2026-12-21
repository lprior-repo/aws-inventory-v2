#![forbid(unsafe_code)]

// Flux checks the same production threshold predicate used by the waste core.
#[path = "../../crates/assessment/src/waste/wnetwork08/core.rs"]
mod production_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn threshold_boundaries() -> bool {
    !production_core::meets_threshold(999, 1_000)
        && production_core::meets_threshold(1_000, 1_000)
        && production_core::meets_threshold(1_001, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn invalid_thresholds_do_not_admit() -> bool {
    !production_core::meets_threshold(1, 0) && !production_core::meets_threshold(1, -1)
}

#[cfg_attr(flux, flux::sig(fn(bytes: i128, threshold_bytes: i128) -> bool[0 < threshold_bytes && threshold_bytes <= bytes]))]
pub fn symbolic_threshold(bytes: i128, threshold_bytes: i128) -> bool {
    production_core::meets_threshold(bytes, threshold_bytes)
}
