#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother08/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(expiry: i128[@expiry], cutoff: i128[@cutoff]) -> bool[expiry <= cutoff]))]
pub fn expiry_is_at_or_before_cutoff(expiry: i128, cutoff: i128) -> bool {
    flux_core::expiry_passed(expiry, cutoff)
}

#[cfg_attr(flux, flux::sig(fn(protected: bool[@is_protected]) -> bool[!is_protected]))]
pub fn unprotected_stack_can_be_cleaned(protected: bool) -> bool {
    flux_core::cleanup_is_allowed(protected)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn expiry_exactly_at_cutoff_is_passed() -> bool {
    expiry_is_at_or_before_cutoff(1_999_913_600i128, 1_999_913_600i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn expiry_one_second_after_cutoff_is_not_passed() -> bool {
    expiry_is_at_or_before_cutoff(1_999_913_601i128, 1_999_913_600i128)
}
