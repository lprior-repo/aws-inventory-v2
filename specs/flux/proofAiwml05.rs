//! Flux obligations bind directly to the ML decision kernels called by production.

#[path = "../../crates/assessment/src/waste/wml05/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_positive_threshold_is_priced() -> bool {
    flux_core::priced_at_threshold(10, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_below_threshold_is_not_priced() -> bool {
    flux_core::priced_at_threshold(9, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_above_threshold_is_priced() -> bool {
    flux_core::priced_at_threshold(11, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_is_not_priced_at_zero_threshold() -> bool {
    flux_core::priced_at_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_invocation_component_is_not_active() -> bool {
    flux_core::component_is_active(true, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn positive_invocation_component_is_active() -> bool {
    flux_core::component_is_active(true, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_component_count_is_not_active() -> bool {
    flux_core::component_is_active(true, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_below_vector_ceiling_is_not_at_or_above_ceiling() -> bool {
    flux_core::vector_at_or_above_ceiling(true, 19, 20)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_vector_ceiling_is_at_or_above_ceiling() -> bool {
    flux_core::vector_at_or_above_ceiling(true, 20, 20)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_above_vector_ceiling_is_at_or_above_ceiling() -> bool {
    flux_core::vector_at_or_above_ceiling(true, 21, 20)
}
