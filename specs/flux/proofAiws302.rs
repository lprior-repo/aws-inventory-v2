#[path = "../../crates/assessment/src/waste/ws302/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn(age_present: bool, age: i128, gib_present: bool, gib: i128, qualified_gib_present: bool, qualified_gib: i128, lookback_days: i128, minimum_gib: i128) -> bool{v: v == (age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback_days && qualified_gib_present && qualified_gib >= 0 && qualified_gib <= gib && qualified_gib >= minimum_gib)}))]
fn stale_threshold_matches_production(
    age_present: bool,
    age: i128,
    gib_present: bool,
    gib: i128,
    qualified_gib_present: bool,
    qualified_gib: i128,
    lookback_days: i128,
    minimum_gib: i128,
) -> bool {
    production::stale_evidence_eligible(
        age_present,
        age,
        gib_present,
        gib,
        qualified_gib_present,
        qualified_gib,
        lookback_days,
        minimum_gib,
    )
}

#[cfg_attr(flux, flux::sig(fn(lifecycle_present: bool, lifecycle_enabled: bool, count_present: bool, count: i128, qualified_count_present: bool, qualified_count: i128, minimum_count: i128, current_present: bool, current: bool, no_remaining_present: bool, no_remaining: bool) -> bool{v: v == (lifecycle_present && lifecycle_enabled && count_present && count >= 0 && qualified_count_present && qualified_count >= 0 && qualified_count <= count && qualified_count >= minimum_count && current_present && current && no_remaining_present && no_remaining)}))]
fn marker_threshold_matches_production(
    lifecycle_present: bool,
    lifecycle_enabled: bool,
    count_present: bool,
    count: i128,
    qualified_count_present: bool,
    qualified_count: i128,
    minimum_count: i128,
    current_present: bool,
    current: bool,
    no_remaining_present: bool,
    no_remaining: bool,
) -> bool {
    production::marker_evidence_eligible(
        lifecycle_present,
        lifecycle_enabled,
        count_present,
        count,
        qualified_count_present,
        qualified_count,
        minimum_count,
        current_present,
        current,
        no_remaining_present,
        no_remaining,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_exact_lookback_and_gib_minimum_are_included() -> bool {
    stale_threshold_matches_production(true, 90, true, 1, true, 1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn stale_one_day_and_gib_above_minimum_are_included() -> bool {
    stale_threshold_matches_production(true, 91, true, 2, true, 2, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_one_day_below_lookback_is_rejected() -> bool {
    stale_threshold_matches_production(true, 89, true, 1, true, 1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_one_gib_below_minimum_is_rejected() -> bool {
    stale_threshold_matches_production(true, 90, true, 0, true, 0, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_total_without_age_qualified_minimum_is_rejected() -> bool {
    stale_threshold_matches_production(true, 90, true, 100, true, 0, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn only_half_gib_qualifies_even_if_aggregate_is_large() -> bool {
    stale_threshold_matches_production(true, 95, true, 100, true, 0, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn stale_missing_or_negative_evidence_is_rejected() -> bool {
    stale_threshold_matches_production(false, 90, true, 1, true, 1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_exact_count_minimum_with_lifecycle_and_expiry_facts_is_included() -> bool {
    marker_threshold_matches_production(
        true, true, true, 1000, true, 1000, 1000, true, true, true, true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_one_above_minimum_with_lifecycle_is_included() -> bool {
    marker_threshold_matches_production(
        true, true, true, 1001, true, 1001, 1000, true, true, true, true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn marker_one_below_minimum_is_rejected() -> bool {
    marker_threshold_matches_production(
        true, true, true, 999, true, 999, 1000, true, true, true, true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn marker_missing_disabled_or_negative_evidence_is_rejected() -> bool {
    !marker_threshold_matches_production(
        true, false, true, 1000, true, 1000, 1000, true, true, true, true,
    ) && !marker_threshold_matches_production(
        false, true, true, 1000, true, 1000, 1000, true, true, true, true,
    ) && !marker_threshold_matches_production(
        true, true, false, 1000, true, 1000, 1000, true, true, true, true,
    ) && !marker_threshold_matches_production(
        true, true, true, 1000, true, 1000, 1000, false, true, true, true,
    ) && !marker_threshold_matches_production(
        true, true, true, 1000, true, 1000, 1000, true, false, true, true,
    ) && !marker_threshold_matches_production(
        true, true, true, 1000, true, 1000, 1000, true, true, false, true,
    ) && !marker_threshold_matches_production(
        true, true, true, 1000, true, 1000, 1000, true, true, true, false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn total_markers_do_not_substitute_for_individually_qualified_count() -> bool {
    marker_threshold_matches_production(
        true, true, true, 1000, true, 1, 1000, true, true, true, true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn individually_qualified_subset_meets_minimum_when_every_expired_marker_has_source_facts() -> bool
{
    marker_threshold_matches_production(
        true, true, true, 2500, true, 1000, 1000, true, true, true, true,
    )
}
