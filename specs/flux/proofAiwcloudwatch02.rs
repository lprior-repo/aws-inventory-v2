#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcloudwatch02/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days >= 0]))]
pub fn debug_age_admissibility_is_exact(age_days: i128) -> bool {
    flux_core::debug_age_is_admissible(age_days)
}

#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days > flux_core::DEBUG_RETENTION_THRESHOLD_DAYS]))]
pub fn debug_retention_uses_strict_threshold_for_every_age(age_days: i128) -> bool {
    flux_core::debug_age_exceeds_threshold(age_days)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn debug_age_at_threshold_is_not_old() -> bool {
    flux_core::debug_age_exceeds_threshold(flux_core::DEBUG_RETENTION_THRESHOLD_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn debug_age_one_day_below_threshold_is_not_old() -> bool {
    flux_core::debug_age_exceeds_threshold(flux_core::DEBUG_RETENTION_THRESHOLD_DAYS - 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn debug_age_one_day_above_threshold_is_old() -> bool {
    flux_core::debug_age_exceeds_threshold(flux_core::DEBUG_RETENTION_THRESHOLD_DAYS + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_debug_age_is_inadmissible() -> bool {
    flux_core::debug_age_is_admissible(-1)
}

#[cfg_attr(flux, flux::sig(fn(period_day: i128) -> bool[period_day >= 0]))]
pub fn duplicate_period_admissibility_is_exact(period_day: i128) -> bool {
    flux_core::duplicate_period_is_admissible(period_day)
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count >= flux_core::DUPLICATE_MIN_DESTINATIONS]))]
pub fn duplicate_requires_two_destinations_for_every_count(count: usize) -> bool {
    flux_core::duplicate_destination_threshold_met(count)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_destination_is_below_duplicate_threshold() -> bool {
    flux_core::duplicate_destination_threshold_met(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn two_destinations_meet_duplicate_threshold() -> bool {
    flux_core::duplicate_destination_threshold_met(flux_core::DUPLICATE_MIN_DESTINATIONS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn three_destinations_meet_duplicate_threshold() -> bool {
    flux_core::duplicate_destination_threshold_met(flux_core::DUPLICATE_MIN_DESTINATIONS + 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_duplicate_observation_period_is_inadmissible() -> bool {
    flux_core::duplicate_period_is_admissible(-1)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
pub fn checked_cloudwatch_savings_preserve_mathematical_product(
    quantity: i128,
    rate: i128,
) -> Option<i128> {
    flux_core::checked_monthly_savings(quantity, rate)
}
