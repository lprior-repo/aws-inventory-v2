#[cfg_attr(flux, flux::sig(fn(age_present: bool, age: i128, gib_present: bool, gib: i128, qualified_gib_present: bool, qualified_gib: i128, lookback_days: i128, minimum_gib: i128) -> bool{v: v == (age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback_days && qualified_gib_present && qualified_gib >= 0 && qualified_gib <= gib && qualified_gib >= minimum_gib)}))]
pub fn stale_evidence_eligible(
    age_present: bool,
    age: i128,
    gib_present: bool,
    gib: i128,
    qualified_gib_present: bool,
    qualified_gib: i128,
    lookback_days: i128,
    minimum_gib: i128,
) -> bool {
    age_present
        && gib_present
        && age >= 0
        && gib >= 0
        && age >= lookback_days
        && qualified_gib_present
        && qualified_gib >= 0
        && qualified_gib <= gib
        && qualified_gib >= minimum_gib
}

#[cfg_attr(flux, flux::sig(fn(lifecycle_present: bool, lifecycle_enabled: bool, total_count_present: bool, total_count: i128, qualified_count_present: bool, qualified_count: i128, minimum_count: i128, current_present: bool, current: bool, no_remaining_present: bool, no_remaining: bool) -> bool{v: v == (lifecycle_present && lifecycle_enabled && total_count_present && qualified_count_present && total_count >= 0 && qualified_count >= 0 && qualified_count <= total_count && qualified_count >= minimum_count && current_present && current && no_remaining_present && no_remaining)}))]
pub fn marker_evidence_eligible(
    lifecycle_present: bool,
    lifecycle_enabled: bool,
    total_count_present: bool,
    total_count: i128,
    qualified_count_present: bool,
    qualified_count: i128,
    minimum_count: i128,
    current_present: bool,
    current: bool,
    no_remaining_present: bool,
    no_remaining: bool,
) -> bool {
    lifecycle_present
        && lifecycle_enabled
        && total_count_present
        && qualified_count_present
        && total_count >= 0
        && qualified_count >= 0
        && qualified_count <= total_count
        && qualified_count >= minimum_count
        && current_present
        && current
        && no_remaining_present
        && no_remaining
}
