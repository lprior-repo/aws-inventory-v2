//! Refinements against the exact checked arithmetic and policy kernels used by ECS production classifiers.
#[path = "../../crates/assessment/src/waste/wcontainers02/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_memory_quarter_threshold_and_positive_delta_are_admitted() -> bool {
    match (
        flux_core::checked_mul_i128(25, 4),
        flux_core::checked_sub_i128(100, 25),
    ) {
        (Some(scaled), Some(delta)) => flux_core::memory_threshold(scaled, 100, delta),
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_mib_above_quarter_threshold_is_rejected() -> bool {
    match (
        flux_core::checked_mul_i128(26, 4),
        flux_core::checked_sub_i128(100, 26),
    ) {
        (Some(scaled), Some(delta)) => flux_core::memory_threshold(scaled, 100, delta),
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_memory_delta_is_rejected() -> bool {
    match flux_core::checked_sub_i128(100, 100) {
        Some(delta) => flux_core::memory_threshold(0, 100, delta),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quantity_zero_is_legal_but_negative_values_are_not() -> bool {
    flux_core::quantity_admissible(0) && !flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_reservation_quantity_is_inadmissible() -> bool {
    flux_core::quantity_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn memory_requires_known_revision_and_complete_window() -> bool {
    flux_core::memory_evidence_admitted(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn memory_missing_revision_is_inadmissible() -> bool {
    flux_core::memory_evidence_admitted(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn memory_incomplete_window_is_inadmissible() -> bool {
    flux_core::memory_evidence_admitted(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_memory_rate_pricing_preserves_mib_month_units() -> bool {
    flux_core::price_nonnegative(75, 17) == Some(1_275)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn memory_rate_product_overflow_is_not_representable() -> bool {
    match flux_core::price_nonnegative(i128::MAX, 2) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn zero_rate_is_admissible() -> bool {
    flux_core::rate_admissible(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_rate_is_inadmissible() -> bool {
    flux_core::rate_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn positive_reservation_with_zero_tasks_is_selected() -> bool {
    flux_core::reservation_threshold(1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reservation_with_one_task_is_not_selected() -> bool {
    flux_core::reservation_threshold(1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_reserved_units_are_not_selected() -> bool {
    flux_core::reservation_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn reservation_requires_complete_schedule_and_task_history() -> bool {
    flux_core::reservation_evidence_admitted(true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reservation_incomplete_schedule_is_inadmissible() -> bool {
    flux_core::reservation_evidence_admitted(false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reservation_incomplete_task_history_is_inadmissible() -> bool {
    flux_core::reservation_evidence_admitted(true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_reserved_unit_month_pricing_is_preserved() -> bool {
    flux_core::price_nonnegative(3, 19) == Some(57)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reserved_unit_rate_product_overflow_is_not_representable() -> bool {
    match flux_core::price_nonnegative(i128::MAX, 2) {
        Some(_) => true,
        None => false,
    }
}
