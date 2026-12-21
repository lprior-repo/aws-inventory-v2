#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/webs05/flux_core.rs"]
mod flux_core;

#[flux::sig(fn(
    check: i32{check == 0 || check == 1},
    instance: i32{instance == -1 || instance == 0 || instance == 1},
    claim: i32{claim == -1 || claim == 0 || claim == 1}
) -> i32[
    if check == 0 {
        if instance == -1 { 1 } else if instance == 0 { 3 } else { 0 }
    } else {
        if claim == -1 { 2 } else if claim == 0 { 3 } else { 0 }
    }
])]
pub fn signal_uses_only_its_owned_evidence(check: i32, instance: i32, claim: i32) -> i32 {
    flux_core::signal_decision(check, instance, claim)
}

#[flux::sig(fn(window: i128, observed: i128, lookback: i128) -> i32[
    if window < 0 || observed < 0 { 3 }
    else if observed > window { 4 }
    else if window < lookback { 5 }
    else { 0 }
])]
pub fn interval_boundary_codes(window: i128, observed: i128, lookback: i128) -> i32 {
    flux_core::interval_decision(true, window, true, observed, lookback)
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_exact_threshold_and_lookback_are_admitted() -> bool {
    flux_core::signal_decision(0, 1, -1) == 0
        && flux_core::interval_decision(
            true,
            flux_core::stopped_lookback_days(),
            true,
            flux_core::stopped_threshold_days(),
            flux_core::stopped_lookback_days(),
        ) == 0
        && flux_core::threshold_decision(
            true,
            flux_core::stopped_threshold_days(),
            flux_core::stopped_threshold_days(),
        ) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn unclaimed_exact_threshold_and_lookback_are_admitted() -> bool {
    flux_core::signal_decision(1, -1, 1) == 0
        && flux_core::interval_decision(
            true,
            flux_core::unclaimed_lookback_days(),
            true,
            flux_core::unclaimed_threshold_days(),
            flux_core::unclaimed_lookback_days(),
        ) == 0
        && flux_core::threshold_decision(
            true,
            flux_core::unclaimed_threshold_days(),
            flux_core::unclaimed_threshold_days(),
        ) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn adjacent_signal_and_lookback_boundaries_are_rejected() -> bool {
    flux_core::signal_decision(0, 0, -1) == 3
        && flux_core::signal_decision(1, -1, 0) == 3
        && flux_core::interval_decision(
            true,
            flux_core::stopped_lookback_days() - 1,
            true,
            flux_core::stopped_threshold_days(),
            flux_core::stopped_lookback_days(),
        ) == 5
        && flux_core::interval_decision(
            true,
            flux_core::unclaimed_lookback_days() - 1,
            true,
            flux_core::unclaimed_threshold_days(),
            flux_core::unclaimed_lookback_days(),
        ) == 5
        && flux_core::threshold_decision(
            true,
            flux_core::stopped_threshold_days() - 1,
            flux_core::stopped_threshold_days(),
        ) == 2
        && flux_core::threshold_decision(
            true,
            flux_core::unclaimed_threshold_days() - 1,
            flux_core::unclaimed_threshold_days(),
        ) == 2
}

#[flux::sig(fn() -> bool[true])]
pub fn missing_or_inadmissible_evidence_is_not_priced_or_matched() -> bool {
    flux_core::signal_decision(0, -1, -1) == 1
        && flux_core::signal_decision(1, -1, -1) == 2
        && flux_core::interval_decision(false, 90, true, 30, 90) == 1
        && flux_core::interval_decision(true, 90, false, 30, 90) == 2
        && flux_core::scope_decision(false, false) == 1
        && flux_core::scope_decision(true, false) == 2
        && flux_core::threshold_decision(false, 0, 30) == 1
        && flux_core::threshold_decision(true, -1, 30) == 2
}

#[flux::sig(fn() -> bool[true])]
pub fn fixed_point_rate_conversion_requires_exact_gib_month_units() -> bool {
    flux_core::scaled_rate_micros(50_000_000, true) == Some(5_000)
        && flux_core::scaled_rate_micros(50_000_001, true) == None
        && flux_core::scaled_rate_micros(50_000_000, false) == None
}

#[flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[
    i128::MIN <= quantity * rate && quantity * rate <= i128::MAX
])]
pub fn deployed_checked_monthly_micros(quantity: i128, rate: i128) -> Option<i128> {
    flux_core::checked_monthly_micros(quantity, rate)
}
