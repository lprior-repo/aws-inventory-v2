//! Production-linked Flux proofs for the Balancing threshold decision core.
//! Each wrapper calls the same `threshold_met` function compiled into the
//! assessment crate; no threshold implementation is duplicated here.

#[path = "../../crates/assessment/src/waste/wbalancing05/core/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn(count: i128, threshold: i128) -> bool[count == threshold]))]
fn unreferenced_shared_listener_requires_exact_zero(count: i128, threshold: i128) -> bool {
    decision::threshold_met(count, threshold, false)
}

#[cfg_attr(flux, flux::sig(fn(count: i128, threshold: i128) -> bool[count >= threshold]))]
fn duplicate_overlapping_footprint_requires_at_least_threshold(count: i128, threshold: i128) -> bool {
    decision::threshold_met(count, threshold, true)
}
