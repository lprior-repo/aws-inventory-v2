#[cfg(inventory_verus)]
use crate::{verus_spec, verus_verify};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

#[cfg_attr(inventory_verus, crate::verus_verify)]
#[cfg_attr(flux, flux::refined_by(listing_complete: bool, age_present: bool, age: int, gib_present: bool, gib: int, qualified_gib_present: bool, qualified_gib: int, lookback: int, minimum: int))]
#[allow(dead_code)]
pub struct StaleEvidenceInput {
    #[cfg_attr(flux, flux::field(bool[listing_complete]))]
    pub version_listing_complete: bool,
    #[cfg_attr(flux, flux::field(bool[age_present]))]
    pub age_present: bool,
    #[cfg_attr(flux, flux::field(i128[age]))]
    pub age_days: i128,
    #[cfg_attr(flux, flux::field(bool[gib_present]))]
    pub gib_present: bool,
    #[cfg_attr(flux, flux::field(i128[gib]))]
    pub noncurrent_gib: i128,
    #[cfg_attr(flux, flux::field(bool[qualified_gib_present]))]
    pub qualified_gib_present: bool,
    #[cfg_attr(flux, flux::field(i128[qualified_gib]))]
    pub age_qualified_gib: i128,
    #[cfg_attr(flux, flux::field(i128[lookback]))]
    pub lookback_days: i128,
    #[cfg_attr(flux, flux::field(i128[minimum]))]
    pub minimum_gib: i128,
}

#[cfg_attr(inventory_verus, crate::verus_verify)]
#[cfg_attr(flux, flux::refined_by(listing_complete: bool, lifecycle_present: bool, lifecycle_enabled: bool, cleanup_present: bool, cleanup_enabled: bool, count_present: bool, count: int, qualified_count_present: bool, qualified_count: int, minimum: int, current_present: bool, current: bool, no_remaining_present: bool, no_remaining: bool))]
#[allow(dead_code)]
pub struct MarkerEvidenceInput {
    #[cfg_attr(flux, flux::field(bool[listing_complete]))]
    pub version_listing_complete: bool,
    #[cfg_attr(flux, flux::field(bool[lifecycle_present]))]
    pub lifecycle_present: bool,
    #[cfg_attr(flux, flux::field(bool[lifecycle_enabled]))]
    pub lifecycle_enabled: bool,
    #[cfg_attr(flux, flux::field(bool[cleanup_present]))]
    pub cleanup_present: bool,
    #[cfg_attr(flux, flux::field(bool[cleanup_enabled]))]
    pub cleanup_enabled: bool,
    #[cfg_attr(flux, flux::field(bool[count_present]))]
    pub count_present: bool,
    #[cfg_attr(flux, flux::field(i128[count]))]
    pub count: i128,
    #[cfg_attr(flux, flux::field(bool[qualified_count_present]))]
    pub qualified_count_present: bool,
    #[cfg_attr(flux, flux::field(i128[qualified_count]))]
    pub qualified_count: i128,
    #[cfg_attr(flux, flux::field(i128[minimum]))]
    pub minimum_count: i128,
    #[cfg_attr(flux, flux::field(bool[current_present]))]
    pub current_present: bool,
    #[cfg_attr(flux, flux::field(bool[current]))]
    pub current: bool,
    #[cfg_attr(flux, flux::field(bool[no_remaining_present]))]
    pub no_remaining_present: bool,
    #[cfg_attr(flux, flux::field(bool[no_remaining]))]
    pub no_remaining: bool,
}

#[cfg_attr(flux, flux::sig(fn(input: StaleEvidenceInput[@listing_complete, @age_present, @age, @gib_present, @gib, @qualified_gib_present, @qualified_gib, @lookback, @minimum]) -> bool{v: v == (listing_complete && age_present && gib_present && age >= 0 && gib > 0 && age >= lookback && qualified_gib_present && qualified_gib > 0 && qualified_gib >= 0 && qualified_gib <= gib && qualified_gib >= minimum)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (input.version_listing_complete
        && input.age_present
        && input.age_days >= 0
        && input.gib_present
        && input.noncurrent_gib > 0
        && input.age_days >= input.lookback_days
        && input.qualified_gib_present
        && input.age_qualified_gib > 0
        && input.age_qualified_gib >= 0
        && input.age_qualified_gib <= input.noncurrent_gib
        && input.age_qualified_gib >= input.minimum_gib),
))]
#[allow(dead_code)]
pub fn stale_evidence_eligible(input: StaleEvidenceInput) -> bool {
    input.version_listing_complete
        && input.age_present
        && input.gib_present
        && input.age_days >= 0
        && input.noncurrent_gib > 0
        && input.age_days >= input.lookback_days
        && input.qualified_gib_present
        && input.age_qualified_gib > 0
        && input.age_qualified_gib >= 0
        && input.age_qualified_gib <= input.noncurrent_gib
        && input.age_qualified_gib >= input.minimum_gib
}

#[cfg_attr(flux, flux::sig(fn(input: MarkerEvidenceInput[@listing_complete, @lifecycle_present, @lifecycle_enabled, @cleanup_present, @cleanup_enabled, @count_present, @count, @qualified_count_present, @qualified_count, @minimum, @current_present, @current, @no_remaining_present, @no_remaining]) -> bool{v: v == (listing_complete && lifecycle_present && lifecycle_enabled && cleanup_present && cleanup_enabled && count_present && qualified_count_present && count > 0 && qualified_count > 0 && qualified_count <= count && qualified_count >= minimum && current_present && current && no_remaining_present && no_remaining)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (input.version_listing_complete
        && input.lifecycle_present
        && input.lifecycle_enabled
        && input.cleanup_present
        && input.cleanup_enabled
        && input.count_present
        && input.count >= 0
        && input.qualified_count_present
        && input.qualified_count >= 0
        && input.count > 0
        && input.qualified_count > 0
        && input.qualified_count <= input.count
        && input.qualified_count >= input.minimum_count
        && input.current_present
        && input.current
        && input.no_remaining_present
        && input.no_remaining),
))]
#[allow(dead_code)]
pub fn marker_evidence_eligible(input: MarkerEvidenceInput) -> bool {
    input.version_listing_complete
        && input.lifecycle_present
        && input.lifecycle_enabled
        && input.cleanup_present
        && input.cleanup_enabled
        && input.count_present
        && input.qualified_count_present
        && input.count >= 0
        && input.qualified_count >= 0
        && input.count > 0
        && input.qualified_count > 0
        && input.qualified_count <= input.count
        && input.qualified_count >= input.minimum_count
        && input.current_present
        && input.current
        && input.no_remaining_present
        && input.no_remaining
}
