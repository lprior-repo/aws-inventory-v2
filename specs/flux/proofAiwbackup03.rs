//! Flux contracts for the exact pure decision helpers used by deployed Backup checks.

#[path = "../../crates/assessment/src/waste/wbackup03/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(age_days: i64{age_days >= 0}) -> bool[age_days >= 90]))]
fn stale_ami_exact_threshold_is_included(age_days: i64) -> bool {
    flux_core::stale_ami_age_is_eligible(age_days)
}

#[cfg_attr(flux, flux::sig(fn(age_days: i64{age_days >= 0 && age_days < 90}) -> bool[false]))]
fn stale_ami_one_below_is_rejected(age_days: i64) -> bool {
    flux_core::stale_ami_age_is_eligible(age_days)
}

#[cfg_attr(flux, flux::sig(fn(age_days: i64{age_days < 0}) -> bool[false]))]
fn stale_ami_negative_age_is_inadmissible(age_days: i64) -> bool {
    flux_core::stale_ami_age_is_eligible(age_days)
}

#[cfg_attr(flux, flux::sig(fn(age_days: i64{age_days >= 90}) -> bool[true]))]
fn stale_ami_all_ages_at_or_above_threshold_are_eligible(age_days: i64) -> bool {
    flux_core::stale_ami_age_is_eligible(age_days)
}

#[cfg_attr(flux, flux::sig(fn(occurrences: i64{occurrences >= 2}) -> bool[true]))]
fn duplicate_schedule_exact_threshold_and_above_are_eligible(occurrences: i64) -> bool {
    flux_core::duplicate_schedule_count_is_eligible(occurrences)
}

#[cfg_attr(flux, flux::sig(fn(occurrences: i64{1 <= occurrences && occurrences < 2}) -> bool[false]))]
fn duplicate_schedule_one_is_below_threshold(occurrences: i64) -> bool {
    flux_core::duplicate_schedule_count_is_eligible(occurrences)
}

#[cfg_attr(flux, flux::sig(fn(occurrences: i64{occurrences < 1}) -> bool[false]))]
fn duplicate_schedule_nonpositive_count_is_inadmissible(occurrences: i64) -> bool {
    flux_core::duplicate_schedule_count_is_valid(occurrences)
}

#[cfg_attr(flux, flux::sig(fn(occurrences: i64{occurrences >= 1}) -> bool[true]))]
fn duplicate_schedule_positive_count_is_admissible(occurrences: i64) -> bool {
    flux_core::duplicate_schedule_count_is_valid(occurrences)
}
