//! Small arithmetic gates shared by the deployed CloudWatch classifier and Flux proofs.

pub const DEBUG_RETENTION_THRESHOLD_DAYS: i128 = 30;
pub const DUPLICATE_MIN_DESTINATIONS: usize = 2;

#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days >= 0]))]
pub fn debug_age_is_admissible(age_days: i128) -> bool {
    age_days >= 0
}

#[cfg_attr(flux, flux::sig(fn(age_days: i128) -> bool[age_days > DEBUG_RETENTION_THRESHOLD_DAYS]))]
pub fn debug_age_exceeds_threshold(age_days: i128) -> bool {
    age_days > DEBUG_RETENTION_THRESHOLD_DAYS
}

#[cfg_attr(flux, flux::sig(fn(period_day: i128) -> bool[period_day >= 0]))]
pub fn duplicate_period_is_admissible(period_day: i128) -> bool {
    period_day >= 0
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count >= DUPLICATE_MIN_DESTINATIONS]))]
pub fn duplicate_destination_threshold_met(count: usize) -> bool {
    count >= DUPLICATE_MIN_DESTINATIONS
}
