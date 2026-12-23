#[path = "../../crates/assessment/src/waste/ws304/flux_core.rs"]
pub mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn cold_ia_positive_boundary() -> bool {
    flux_core::cold_ia_predicate(30, 90, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn cold_ia_oldest_bucket_adverse() -> bool {
    !flux_core::cold_ia_predicate(30, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn cold_ia_incomplete_lookback() -> bool {
    !flux_core::cold_ia_predicate(30, 89, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn archive_minimum_duration_boundary() -> bool {
    flux_core::archive_age_predicate(90, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn archive_before_minimum_duration() -> bool {
    !flux_core::archive_age_predicate(89, 90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn archive_positive_delta() -> bool {
    flux_core::positive_cost_delta(20_000, 5_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn cold_ia_total_cost_positive() -> bool {
    flux_core::positive_cost_delta(20_000, 13_500)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn cold_ia_total_cost_break_even_is_not_positive() -> bool {
    !flux_core::positive_cost_delta(20_000, 20_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
pub fn archive_no_positive_delta() -> bool {
    !flux_core::positive_cost_delta(20_000, 21_000)
}
