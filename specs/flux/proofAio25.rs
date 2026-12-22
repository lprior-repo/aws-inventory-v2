#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/ops/deadlines/decision.rs"]
mod deadline_decision;

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn minimum_subtraction_boundary_is_representable() -> bool {
    deadline_decision::days_remaining(0, i64::MIN) == Some(i64::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn minimum_difference_survives_subtracting_negative_one() -> bool {
    deadline_decision::days_remaining(1, i64::MIN + 1) == Some(i64::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn maximum_subtraction_boundary_is_representable() -> bool {
    deadline_decision::days_remaining(0, i64::MAX) == Some(i64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn underflowing_subtraction_is_rejected() -> bool {
    deadline_decision::days_remaining(1, i64::MIN).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn overflowing_subtraction_is_rejected() -> bool {
    deadline_decision::days_remaining(-1, i64::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn minimum_near_miss_recovers_exact_result() -> bool {
    deadline_decision::days_remaining(1, i64::MIN + 1) == Some(i64::MIN)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn maximum_near_miss_recovers_exact_result() -> bool {
    deadline_decision::days_remaining(-1, i64::MAX - 1) == Some(i64::MAX)
}
