#[path = "../../crates/assessment/src/waste/wcontainers02/flux_core.rs"]
pub mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_memory_quarter_threshold_and_positive_delta_are_admitted() -> bool {
    match (
        flux_core::checked_mul_i128(25, 4),
        flux_core::checked_sub_i128(100, 25),
    ) {
        (Some(scaled), Some(delta)) => flux_core::memory_threshold(scaled, 100, delta),
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_mib_above_quarter_threshold_is_rejected() -> bool {
    match (
        flux_core::checked_mul_i128(26, 4),
        flux_core::checked_sub_i128(100, 26),
    ) {
        (Some(scaled), Some(delta)) => flux_core::memory_threshold(scaled, 100, delta),
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn zero_memory_delta_is_rejected() -> bool {
    match flux_core::checked_sub_i128(100, 100) {
        Some(delta) => flux_core::memory_threshold(0, 100, delta),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn quantity_zero_is_legal_but_negative_values_are_not() -> bool {
    flux_core::quantity_admissible(0) && !flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_reservation_quantity_is_inadmissible() -> bool {
    flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn memory_revision_matches_all_observations() -> bool {
    flux_core::memory_revisions_match(7, 7, 7, 7)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn memory_stale_window_revision_is_rejected() -> bool {
    flux_core::memory_revisions_match(7, 7, 7, 8)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_thirty_day_memory_interval_is_admissible() -> bool {
    flux_core::memory_interval_complete(10, 40)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn full_memory_sample_coverage_is_admissible() -> bool {
    flux_core::memory_sample_coverage(30, 30, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn sparse_memory_sample_coverage_is_inadmissible() -> bool {
    flux_core::memory_sample_coverage(1, 30, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn incomplete_memory_sample_coverage_is_inadmissible() -> bool {
    flux_core::memory_sample_coverage(30, 31, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn clustered_memory_sample_coverage_is_inadmissible() -> bool {
    flux_core::memory_sample_coverage(30, 30, 1, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn twenty_nine_day_memory_interval_is_not_admissible() -> bool {
    flux_core::memory_interval_complete(10, 39)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_memory_interval_start_is_not_admissible() -> bool {
    flux_core::memory_interval_complete(-1, 29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_memory_rate_pricing_preserves_mib_month_units() -> bool {
    match flux_core::price_nonnegative(75, 17) {
        Some(amount) => amount == 1_275,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn memory_rate_product_overflow_is_not_representable() -> bool {
    match flux_core::price_nonnegative(i128::MAX, 2) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn zero_rate_is_admissible() -> bool {
    flux_core::rate_admissible(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_rate_is_inadmissible() -> bool {
    flux_core::rate_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn positive_reservation_with_zero_tasks_is_selected() -> bool {
    flux_core::reservation_threshold(1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn reservation_with_one_task_is_not_selected() -> bool {
    flux_core::reservation_threshold(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn zero_reserved_units_are_not_selected() -> bool {
    flux_core::reservation_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn short_complete_reservation_window_is_inadmissible() -> bool {
    flux_core::reservation_window_coverage(0, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn twenty_nine_day_complete_reservation_window_is_inadmissible() -> bool {
    flux_core::reservation_window_coverage(0, 29, 29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_thirty_day_complete_reservation_window_is_admissible() -> bool {
    flux_core::reservation_window_coverage(0, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn clustered_reservation_window_is_inadmissible() -> bool {
    flux_core::reservation_window_coverage(0, 30, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn zero_length_reservation_window_is_inadmissible() -> bool {
    flux_core::reservation_window_coverage(0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_reservation_window_start_is_inadmissible() -> bool {
    flux_core::reservation_window_coverage(-1, 30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_reserved_unit_month_pricing_is_preserved() -> bool {
    match flux_core::price_nonnegative(3, 19) {
        Some(amount) => amount == 57,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn reserved_unit_rate_product_overflow_is_not_representable() -> bool {
    match flux_core::price_nonnegative(i128::MAX, 2) {
        Some(_) => true,
        None => false,
    }
}
