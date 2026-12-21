//! Flux obligations call the production WS304 evidence-gate functions.

#[path = "../../crates/assessment/src/waste/ws304/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> u8[4]))]
pub fn cold_ia_missing_quantity_is_unknown() -> u8 {
    flux_core::cold_ia_reason(false, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn cold_ia_negative_quantity_boundary_is_rejected() -> u8 {
    flux_core::cold_ia_reason(true, -1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[3]))]
pub fn cold_ia_negative_policy_boundary_is_rejected() -> u8 {
    flux_core::cold_ia_reason(true, 0, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn cold_ia_exact_zero_boundary_is_missing_rate() -> u8 {
    flux_core::cold_ia_reason(true, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn cold_ia_adjacent_positive_boundary_is_missing_rate() -> u8 {
    flux_core::cold_ia_reason(true, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn cold_ia_maximum_nonnegative_evidence_is_missing_rate() -> u8 {
    flux_core::cold_ia_reason(true, i128::MAX, i128::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[4]))]
pub fn archive_missing_quantity_is_unknown() -> u8 {
    flux_core::archive_reason(false, 0, false, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn archive_negative_quantity_boundary_is_rejected() -> u8 {
    flux_core::archive_reason(true, -1, false, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[7]))]
pub fn archive_missing_retrieval_is_unknown() -> u8 {
    flux_core::archive_reason(true, 0, false, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[1]))]
pub fn archive_negative_retrieval_boundary_is_rejected() -> u8 {
    flux_core::archive_reason(true, 0, true, -1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[3]))]
pub fn archive_negative_policy_boundary_is_rejected() -> u8 {
    flux_core::archive_reason(true, 0, true, 0, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn archive_exact_zero_boundary_is_missing_rate() -> u8 {
    flux_core::archive_reason(true, 0, true, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn archive_adjacent_positive_boundary_is_missing_rate() -> u8 {
    flux_core::archive_reason(true, 1, true, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8[5]))]
pub fn archive_maximum_nonnegative_evidence_is_missing_rate() -> u8 {
    flux_core::archive_reason(true, i128::MAX, true, i128::MAX, i128::MAX)
}
