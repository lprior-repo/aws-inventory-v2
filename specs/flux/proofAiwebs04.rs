#[path = "../../crates/assessment/src/waste/webs04/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn io2_at_provisioned_boundary_qualifies() -> bool {
    flux_core::io2_qualifies(4_000, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_one_below_provisioned_boundary_does_not_qualify() -> bool {
    flux_core::io2_qualifies(3_999, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_one_above_p95_boundary_does_not_qualify() -> bool {
    flux_core::io2_qualifies(4_000, 1_001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn io2_low_provisioned_low_p95_does_not_qualify() -> bool {
    flux_core::io2_qualifies(2_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmounted_at_thirty_days_qualifies() -> bool {
    flux_core::unmounted_qualifies(1, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmounted_one_day_short_does_not_qualify() -> bool {
    flux_core::unmounted_qualifies(1, 29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_capacity_does_not_qualify() -> bool {
    flux_core::unmounted_qualifies(0, 30)
}
