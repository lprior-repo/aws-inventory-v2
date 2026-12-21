//! Small production kernel for WS302 quantity qualification, shared with Flux.

#[cfg_attr(flux, flux::sig(fn(age_present: bool, age: i128, gib_present: bool, gib: i128, lookback_days: i128, minimum_gib: i128) -> bool[age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback_days && gib >= minimum_gib]))]
pub fn stale_evidence_eligible(
    age_present: bool,
    age: i128,
    gib_present: bool,
    gib: i128,
    lookback_days: i128,
    minimum_gib: i128,
) -> bool {
    age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback_days && gib >= minimum_gib
}

#[cfg_attr(flux, flux::sig(fn(lifecycle_present: bool, lifecycle_enabled: bool, count_present: bool, count: i128, minimum_count: i128) -> bool[lifecycle_present && lifecycle_enabled && count_present && count >= 0 && count >= minimum_count]))]
pub fn marker_evidence_eligible(
    lifecycle_present: bool,
    lifecycle_enabled: bool,
    count_present: bool,
    count: i128,
    minimum_count: i128,
) -> bool {
    lifecycle_present && lifecycle_enabled && count_present && count >= 0 && count >= minimum_count
}
