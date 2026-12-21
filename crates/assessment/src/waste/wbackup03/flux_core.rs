//! Small arithmetic decisions shared by the deployed Backup classifiers and
//! their Flux contracts.

pub const STALE_AMI_AGE_DAYS: i64 = 90;
pub const DUPLICATE_SCHEDULE_COUNT: i64 = 2;

#[cfg_attr(
    flux,
    flux::sig(fn(age_days: i64) -> bool[age_days >= 90])
)]
pub(crate) fn stale_ami_age_is_eligible(age_days: i64) -> bool {
    age_days >= STALE_AMI_AGE_DAYS
}

#[cfg_attr(
    flux,
    flux::sig(fn(occurrence_count: i64) -> bool[occurrence_count >= 2])
)]
pub(crate) fn duplicate_schedule_count_is_eligible(occurrence_count: i64) -> bool {
    occurrence_count >= DUPLICATE_SCHEDULE_COUNT
}

#[cfg_attr(
    flux,
    flux::sig(fn(occurrence_count: i64) -> bool[occurrence_count >= 1])
)]
pub(crate) fn duplicate_schedule_count_is_valid(occurrence_count: i64) -> bool {
    occurrence_count >= 1
}
