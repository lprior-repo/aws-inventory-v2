#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/ops/deadlines/decision.rs"]
mod deadline_decision;

#[cfg_attr(flux, flux::sig(fn() -> Option<i64[i64::MIN]>[true]))]
pub fn minimum_subtraction_boundary_is_representable() -> Option<i64> {
    deadline_decision::days_remaining(0, i64::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64[i64::MIN]>[true]))]
pub fn minimum_difference_survives_subtracting_negative_one() -> Option<i64> {
    deadline_decision::days_remaining(1, i64::MIN + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64[i64::MAX]>[true]))]
pub fn maximum_subtraction_boundary_is_representable() -> Option<i64> {
    deadline_decision::days_remaining(0, i64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64>[false]))]
pub fn underflowing_subtraction_is_rejected() -> Option<i64> {
    deadline_decision::days_remaining(1, i64::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64>[false]))]
pub fn overflowing_subtraction_is_rejected() -> Option<i64> {
    deadline_decision::days_remaining(-1, i64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64[i64::MIN]>[true]))]
pub fn minimum_near_miss_recovers_exact_result() -> Option<i64> {
    deadline_decision::days_remaining(1, i64::MIN + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i64[i64::MAX]>[true]))]
pub fn maximum_near_miss_recovers_exact_result() -> Option<i64> {
    deadline_decision::days_remaining(-1, i64::MAX - 1)
}
