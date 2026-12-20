#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const MAX_CE_PERIODS: usize = 12;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_GROUPS_PER_PERIOD: usize = 4096;
pub const MAX_CE_DIMENSIONS: usize = 5;
pub const MAX_CE_METRICS_PER_GROUP: usize = 16;
pub const MAX_CE_AMOUNT_BYTES: usize = 128;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(status: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageStatus {
    #[cfg_attr(flux, flux::variant(CoverageStatus[0]))]
    ResponseComplete,
    #[cfg_attr(flux, flux::variant(CoverageStatus[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(CoverageStatus[2]))]
    ObservedEmpty,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == CoverageStatus::Partial) == has_next_page,
    (result == CoverageStatus::ObservedEmpty) == (!has_next_page && points_empty),
    (result == CoverageStatus::ResponseComplete) == (!has_next_page && !points_empty),
))]
#[cfg_attr(flux, flux::sig(fn(has_next_page: bool, points_empty: bool) -> CoverageStatus[if has_next_page { 1 } else if points_empty { 2 } else { 0 }]))]
pub(crate) const fn coverage_status(has_next_page: bool, points_empty: bool) -> CoverageStatus {
    if has_next_page {
        CoverageStatus::Partial
    } else if points_empty {
        CoverageStatus::ObservedEmpty
    } else {
        CoverageStatus::ResponseComplete
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= 12),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 12]))]
pub const fn period_count_within_limit(count: usize) -> bool {
    count <= 12
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= 4096),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 4096]))]
pub const fn group_count_within_limit(count: usize) -> bool {
    count <= MAX_CE_GROUPS_PER_PERIOD
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= 5),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 5]))]
pub const fn dimension_count_within_limit(count: usize) -> bool {
    count <= 5
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= 16),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 16]))]
pub const fn metric_count_within_limit(count: usize) -> bool {
    count <= 16
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (bytes <= 128),))]
#[cfg_attr(flux, flux::sig(fn(bytes: usize) -> bool[bytes <= 128]))]
pub const fn amount_bytes_within_limit(bytes: usize) -> bool {
    bytes <= 128
}
