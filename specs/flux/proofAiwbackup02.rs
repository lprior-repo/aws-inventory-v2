#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wbackup02.rs"]
mod wbackup02;

use wbackup02::EXPIRY_THRESHOLD_DAYS;
use wbackup02::flux_core::{expiry_threshold_reached, policy_threshold_is_fixed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceKey {
    account: i128,
    region: i128,
    kind: i128,
    id: i128,
}

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days >= EXPIRY_THRESHOLD_DAYS]))]
pub fn expiry_at_threshold_is_reached(days: i128) -> bool {
    expiry_threshold_reached(days, EXPIRY_THRESHOLD_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn expiry_threshold_boundary_is_reached() -> bool {
    expiry_threshold_reached(EXPIRY_THRESHOLD_DAYS, EXPIRY_THRESHOLD_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn one_day_before_expiry_threshold_is_not_reached() -> bool {
    let result = expiry_threshold_reached(EXPIRY_THRESHOLD_DAYS - 1, EXPIRY_THRESHOLD_DAYS);
    !result
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn fixed_policy_threshold_is_accepted() -> bool {
    policy_threshold_is_fixed(EXPIRY_THRESHOLD_DAYS, EXPIRY_THRESHOLD_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn mismatched_policy_threshold_is_rejected() -> bool {
    let result = policy_threshold_is_fixed(EXPIRY_THRESHOLD_DAYS - 1, EXPIRY_THRESHOLD_DAYS);
    !result
}
