//! Flux contracts over the exact numeric kernels used by both Backup IDs.

#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wbackup01/flux_core.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn(created: i64, window_end: i64) -> i128))]
pub fn backup_age_arithmetic_is_widened_before_subtraction(created: i64, window_end: i64) -> i128 {
    decision::age_days(created, window_end)
}

#[cfg_attr(flux, flux::sig(fn(age: i128) -> bool))]
pub fn backup_age_representability_gate(age: i128) -> bool {
    decision::age_is_admissible(age)
}

#[cfg_attr(flux, flux::sig(fn(age: i64) -> bool[age >= 91]))]
pub fn old_manual_snapshot_threshold(age: i64) -> bool {
    decision::old_manual_age_meets_threshold(age)
}

#[cfg_attr(flux, flux::sig(fn(age: i64) -> bool[age >= 91]))]
pub fn unreferenced_ebs_snapshot_threshold(age: i64) -> bool {
    decision::unreferenced_ebs_age_meets_threshold(age)
}

#[cfg_attr(flux, flux::sig(fn(observed_at_ms: u64) -> u64))]
pub fn backup_milliseconds_to_epoch_days(observed_at_ms: u64) -> u64 {
    decision::observed_at_epoch_day(observed_at_ms)
}

#[cfg_attr(flux, flux::sig(fn(window_end_day: i64, observed_at_day: i64, evidence_period: u64) -> bool))]
pub fn backup_observation_interval_gate(
    window_end_day: i64,
    observed_at_day: i64,
    evidence_period: u64,
) -> bool {
    decision::interval_days_valid(window_end_day, observed_at_day, evidence_period)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn old_manual_90_days_is_rejected() -> bool {
    decision::old_manual_age_meets_threshold(90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn old_manual_91_days_is_accepted() -> bool {
    decision::old_manual_age_meets_threshold(91)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn old_manual_92_days_is_accepted() -> bool {
    decision::old_manual_age_meets_threshold(92)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn old_manual_negative_age_is_rejected() -> bool {
    decision::age_is_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn old_manual_maximum_i64_age_is_admitted() -> bool {
    decision::age_is_admissible(9223372036854775807)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn old_manual_overflow_age_is_rejected() -> bool {
    decision::age_is_admissible(9223372036854775808)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn unreferenced_ebs_90_days_is_rejected() -> bool {
    decision::unreferenced_ebs_age_meets_threshold(90)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn unreferenced_ebs_91_days_is_accepted() -> bool {
    decision::unreferenced_ebs_age_meets_threshold(91)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn unreferenced_ebs_92_days_is_accepted() -> bool {
    decision::unreferenced_ebs_age_meets_threshold(92)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn unreferenced_ebs_negative_age_is_rejected() -> bool {
    decision::age_is_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn unreferenced_ebs_maximum_i64_age_is_admitted() -> bool {
    decision::age_is_admissible(9223372036854775807)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn unreferenced_ebs_overflow_age_is_rejected() -> bool {
    decision::age_is_admissible(9223372036854775808)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn evidence_at_observation_end_is_admitted() -> bool {
    decision::interval_days_valid(120, 120, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn evidence_at_lookback_boundary_is_admitted() -> bool {
    decision::interval_days_valid(120, 150, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn evidence_beyond_lookback_is_rejected() -> bool {
    decision::interval_days_valid(120, 151, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn evidence_before_observation_window_is_rejected() -> bool {
    decision::interval_days_valid(120, 119, 30)
}
