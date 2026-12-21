#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (evidence_candidate && days >= minimum)))]
#[cfg_attr(flux, flux::sig(fn(evidence_candidate: bool, days: i64, minimum: i64) -> bool{v: v == (evidence_candidate && days >= minimum)}))]
pub(crate) fn warm_tier_evidence_is_eligible(
    evidence_candidate: bool,
    days: i64,
    minimum: i64,
) -> bool {
    evidence_candidate && days >= minimum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (tier_bytes >= 0)))]
#[cfg_attr(flux, flux::sig(fn(tier_bytes: i128) -> bool{v: v == (tier_bytes >= 0)}))]
pub(crate) fn quantity_is_nonnegative(tier_bytes: i128) -> bool {
    tier_bytes >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires tier_bytes >= 0, ensures
    result as int * 1_073_741_824 <= tier_bytes as int
        && (tier_bytes as int) < (result as int + 1) * 1_073_741_824,
))]
#[cfg_attr(flux, flux::sig(fn(tier_bytes: i128{tier_bytes >= 0}) -> i128{units: 0 <= units && units * 1_073_741_824 <= tier_bytes && tier_bytes < (units + 1) * 1_073_741_824}))]
pub(crate) fn whole_gib_units(tier_bytes: i128) -> i128 {
    tier_bytes / 1_073_741_824
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (rate >= 0)))]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool{v: v == (rate >= 0)}))]
pub(crate) fn rate_is_nonnegative(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0 && cost >= threshold),
))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub(crate) fn threshold_is_met(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub(crate) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cold_configured && cleanup_eligible_legal_hold)))]
#[cfg_attr(flux, flux::sig(fn(cold_configured: bool, cleanup_eligible_legal_hold: bool) -> bool{v: v == (cold_configured && cleanup_eligible_legal_hold)}))]
pub(crate) fn legal_hold_cleanup_exclusion_applies(
    cold_configured: bool,
    cleanup_eligible_legal_hold: bool,
) -> bool {
    cold_configured && cleanup_eligible_legal_hold
}
