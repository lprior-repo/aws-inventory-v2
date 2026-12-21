//! Flux proofs call the shared production WS302 quantity-eligibility kernel.

#[path = "../../crates/assessment/src/waste/ws302/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn(age_present: bool, age: i128, gib_present: bool, gib: i128, lookback_days: i128, minimum_gib: i128) -> bool[age_present && gib_present && age >= 0 && gib >= 0 && age >= lookback_days && gib >= minimum_gib]))]
fn stale_threshold_matches_production(
    age_present: bool,
    age: i128,
    gib_present: bool,
    gib: i128,
    lookback_days: i128,
    minimum_gib: i128,
) -> bool {
    production::stale_evidence_eligible(
        age_present,
        age,
        gib_present,
        gib,
        lookback_days,
        minimum_gib,
    )
}

#[cfg_attr(flux, flux::sig(fn(lifecycle_present: bool, lifecycle_enabled: bool, count_present: bool, count: i128, minimum_count: i128) -> bool[lifecycle_present && lifecycle_enabled && count_present && count >= 0 && count >= minimum_count]))]
fn marker_threshold_matches_production(
    lifecycle_present: bool,
    lifecycle_enabled: bool,
    count_present: bool,
    count: i128,
    minimum_count: i128,
) -> bool {
    production::marker_evidence_eligible(
        lifecycle_present,
        lifecycle_enabled,
        count_present,
        count,
        minimum_count,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stale_exact_lookback_and_gib_minimum_are_included() -> bool {
    stale_threshold_matches_production(true, 90, true, 1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stale_one_day_and_gib_above_minimum_are_included() -> bool {
    stale_threshold_matches_production(true, 91, true, 2, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stale_one_day_below_lookback_is_rejected() -> bool {
    stale_threshold_matches_production(true, 89, true, 1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stale_one_gib_below_minimum_is_rejected() -> bool {
    stale_threshold_matches_production(true, 90, true, 0, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stale_missing_or_negative_evidence_is_rejected() -> bool {
    !stale_threshold_matches_production(false, 90, true, 1, 90, 1)
        && !stale_threshold_matches_production(true, 90, false, 1, 90, 1)
        && !stale_threshold_matches_production(true, -1, true, 1, 90, 1)
        && !stale_threshold_matches_production(true, 90, true, -1, 90, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn marker_exact_count_minimum_with_lifecycle_is_included() -> bool {
    marker_threshold_matches_production(true, true, true, 1000, 1000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn marker_one_above_minimum_with_lifecycle_is_included() -> bool {
    marker_threshold_matches_production(true, true, true, 1001, 1000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn marker_one_below_minimum_is_rejected() -> bool {
    !marker_threshold_matches_production(true, true, true, 999, 1000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn marker_missing_disabled_or_negative_evidence_is_rejected() -> bool {
    !marker_threshold_matches_production(false, true, true, 1000, 1000)
        && !marker_threshold_matches_production(true, false, true, 1000, 1000)
        && !marker_threshold_matches_production(true, true, false, 1000, 1000)
        && !marker_threshold_matches_production(true, true, true, -1, 1000)
}
