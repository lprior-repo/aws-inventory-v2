pub(crate) const GIB: i128 = 1_073_741_824;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(evidence_candidate: bool, days: i64, minimum: i64) -> bool[evidence_candidate && days >= minimum]))]
pub(crate) fn warm_tier_evidence_is_eligible(
    evidence_candidate: bool,
    days: i64,
    minimum: i64,
) -> bool {
    evidence_candidate && days >= minimum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(tier_bytes: i128) -> bool[tier_bytes >= 0]))]
pub(crate) fn quantity_is_nonnegative(tier_bytes: i128) -> bool {
    tier_bytes >= 0
}

/// Convert a proven nonnegative byte quantity into whole GiB units.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(tier_bytes: i128{tier_bytes >= 0}) -> i128{units: 0 <= units && units * GIB <= tier_bytes && tier_bytes < (units + 1) * GIB}))]
pub(crate) fn whole_gib_units(tier_bytes: i128) -> i128 {
    tier_bytes / GIB
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
pub(crate) fn rate_is_nonnegative(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
pub(crate) fn threshold_is_met(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(cold_configured: bool, cleanup_eligible_legal_hold: bool) -> bool[cold_configured && cleanup_eligible_legal_hold]))]
pub(crate) fn legal_hold_cleanup_exclusion_applies(
    cold_configured: bool,
    cleanup_eligible_legal_hold: bool,
) -> bool {
    cold_configured && cleanup_eligible_legal_hold
}
