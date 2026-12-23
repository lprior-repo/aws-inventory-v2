#[path = "../../crates/assessment/src/waste/ws307/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days == 90]))]
pub fn complete_lookback_requires_exactly_ninety_days(days: i128) -> bool {
    flux_core::complete_90d(days)
}

#[cfg_attr(flux, flux::sig(fn(objects: u64, active: bool, retention_inactive: bool) -> bool[objects == 0 && !active && retention_inactive]))]
pub fn empty_inventory_requires_zero_objects_no_config_and_inactive_retention(
    objects: u64,
    active: bool,
    retention_inactive: bool,
) -> bool {
    flux_core::inventory_destination_value(objects, active, retention_inactive)
}

#[cfg_attr(flux, flux::sig(fn(exports: u64, reads: u64, retention_inactive: bool) -> bool[exports > 0 && reads == 0 && retention_inactive]))]
pub fn unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(
    exports: u64,
    reads: u64,
    retention_inactive: bool,
) -> bool {
    flux_core::analytics_exports_value(exports, reads, retention_inactive)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_lookback_is_accepted() -> bool {
    complete_lookback_requires_exactly_ninety_days(90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn short_lookback_is_rejected() -> bool {
    complete_lookback_requires_exactly_ninety_days(89)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn long_lookback_is_rejected() -> bool {
    complete_lookback_requires_exactly_ninety_days(91)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn empty_unconfigured_destination_with_inactive_retention_is_eligible() -> bool {
    empty_inventory_requires_zero_objects_no_config_and_inactive_retention(0, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn configured_destination_is_excluded() -> bool {
    !empty_inventory_requires_zero_objects_no_config_and_inactive_retention(0, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn nonempty_destination_is_excluded() -> bool {
    !empty_inventory_requires_zero_objects_no_config_and_inactive_retention(1, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn generated_unread_exports_with_inactive_retention_are_eligible() -> bool {
    unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(1, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exports_with_consumer_reads_are_excluded() -> bool {
    !unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(1, 1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn absent_exports_are_excluded() -> bool {
    !unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(0, 0, true)
}
