#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wml01/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[3]>[true]))]
pub fn required_minimum_for_p95_two() -> Option<u64> {
    decision::required_minimum_replicas(2)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[4]>[true]))]
pub fn required_minimum_for_p95_three() -> Option<u64> {
    decision::required_minimum_replicas(3)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[u64::MAX]>[true]))]
pub fn required_minimum_for_largest_u64_result() -> Option<u64> {
    decision::required_minimum_replicas(14_757_395_258_967_641_292)
}
