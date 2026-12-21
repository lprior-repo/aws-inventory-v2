#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub const STALE_AMI_AGE_DAYS: i64 = 90;
    pub const DUPLICATE_SCHEDULE_COUNT: i64 = 2;
    pub const DUPLICATE_SCHEDULE_LOOKBACK_DAYS: i64 = 30;
}

#[cfg(not(inventory_verus))]
pub const STALE_AMI_AGE_DAYS: i64 = 90;
#[cfg(not(inventory_verus))]
pub const DUPLICATE_SCHEDULE_COUNT: i64 = 2;
#[cfg(not(inventory_verus))]
pub const DUPLICATE_SCHEDULE_LOOKBACK_DAYS: i64 = 30;

#[cfg_attr(
    flux,
    flux::sig(fn(age_days: i64) -> bool[age_days >= 90])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (age_days >= STALE_AMI_AGE_DAYS),
))]
pub(crate) fn stale_ami_age_is_eligible(age_days: i64) -> bool {
    age_days >= STALE_AMI_AGE_DAYS
}

#[cfg_attr(
    flux,
    flux::sig(fn(occurrence_count: i64) -> bool[occurrence_count >= 2])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (occurrence_count >= DUPLICATE_SCHEDULE_COUNT),
))]
pub(crate) fn duplicate_schedule_count_is_eligible(occurrence_count: i64) -> bool {
    occurrence_count >= DUPLICATE_SCHEDULE_COUNT
}

#[cfg_attr(
    flux,
    flux::sig(fn(occurrence_count: i64) -> bool[occurrence_count >= 1])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (occurrence_count >= 1),
))]
pub(crate) fn duplicate_schedule_count_is_valid(occurrence_count: i64) -> bool {
    occurrence_count >= 1
}
