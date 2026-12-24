#[path = "../../crates/assessment/src/waste/ws307/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool[days == 90]))]
pub fn complete_lookback_requires_exactly_ninety_days(days: i128) -> bool {
    flux_core::complete_90d(days)
}

#[cfg_attr(flux, flux::sig(fn(objects: u64, active: bool, report_destination: bool, retention_inactive: bool) -> bool[objects == 0 && !active && !report_destination && retention_inactive]))]
pub fn empty_inventory_requires_zero_objects_no_config_and_inactive_retention(
    objects: u64,
    active: bool,
    report_destination: bool,
    retention_inactive: bool,
) -> bool {
    flux_core::inventory_destination_value(objects, active, report_destination, retention_inactive)
}

#[cfg_attr(flux, flux::sig(fn(exports: u64, reads: u64, registered_consumers: u64, retention_inactive: bool) -> bool[exports > 0 && reads == 0 && registered_consumers == 0 && retention_inactive]))]
pub fn unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(
    exports: u64,
    reads: u64,
    registered_consumers: u64,
    retention_inactive: bool,
) -> bool {
    flux_core::analytics_exports_value(exports, reads, registered_consumers, retention_inactive)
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
    empty_inventory_requires_zero_objects_no_config_and_inactive_retention(0, false, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn configured_destination_is_excluded() -> bool {
    !empty_inventory_requires_zero_objects_no_config_and_inactive_retention(0, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn nonempty_destination_is_excluded() -> bool {
    !empty_inventory_requires_zero_objects_no_config_and_inactive_retention(1, false, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn generated_unread_exports_with_inactive_retention_are_eligible() -> bool {
    unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(1, 0, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exports_with_consumer_reads_are_excluded() -> bool {
    !unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(1, 1, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn absent_exports_are_excluded() -> bool {
    !unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(0, 0, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn registered_consumer_is_excluded_even_without_reads() -> bool {
    !unconsumed_exports_require_generated_exports_no_reads_and_inactive_retention(2, 0, 1, true)
}

#[cfg_attr(flux, flux::sig(fn(complete: bool, history_days: i128, coverage_days: i128, active: bool) -> bool))]
pub fn full_configuration_history_is_required(
    complete: bool,
    history_days: i128,
    coverage_days: i128,
    active: bool,
) -> bool {
    flux_core::inventory_destination_assessment(
        true,
        coverage_days,
        Some(0),
        complete && flux_core::complete_90d(history_days),
        Some(active),
        Some(false),
        Some(true),
    ) == Some(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn active_report_destination_is_excluded() -> bool {
    !empty_inventory_requires_zero_objects_no_config_and_inactive_retention(0, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
pub fn configuration_history_before_boundary_is_rejected() -> bool {
    match flux_core::inventory_destination_assessment(
        true,
        90,
        Some(0),
        false,
        Some(false),
        Some(false),
        Some(true),
    ) {
        None => true,
        Some(_) => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
pub fn missing_registered_consumer_scope_is_not_eligible() -> bool {
    match flux_core::analytics_exports_assessment(
        true,
        90,
        Some(1),
        Some(0),
        false,
        Some(0),
        Some(true),
    ) {
        None => true,
        Some(_) => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
pub fn short_registered_consumer_scope_is_not_eligible() -> bool {
    match flux_core::analytics_exports_assessment(
        true,
        90,
        Some(1),
        Some(0),
        flux_core::complete_90d(89),
        Some(0),
        Some(true),
    ) {
        None => true,
        Some(_) => false,
    }
}
