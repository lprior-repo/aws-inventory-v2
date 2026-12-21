//! Small arithmetic and evidence gates shared by backup classification and Flux.

pub(crate) const MIGRATION_AGE_THRESHOLD_DAYS: i128 = 30;
pub(crate) const ARCHIVE_AGE_THRESHOLD_DAYS: i128 = 90;
pub(crate) const POLICY_LOOKBACK_DAYS: i128 = 30;

#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> i128[result >= left && result >= right])
)]
pub(crate) fn max_days(left: i128, right: i128) -> i128 {
    if left > right { left } else { right }
}

#[cfg_attr(flux, flux::sig(fn(age: i128, threshold: i128) -> bool[age >= threshold]))]
pub(crate) fn age_meets_threshold(age: i128, threshold: i128) -> bool {
    age >= threshold
}

#[cfg_attr(
    flux,
    flux::sig(fn(observed: i128, caller: i128, policy: i128) -> bool[observed >= caller && observed >= policy])
)]
pub(crate) fn lookback_is_sufficient(observed: i128, caller: i128, policy: i128) -> bool {
    observed >= max_days(caller, policy)
}

#[cfg_attr(
    flux,
    flux::sig(fn(age: i128, gib: i128, days: i128) -> bool[age >= 0 && gib >= 0 && days >= 0])
)]
pub(crate) fn quantities_are_admissible(age: i128, gib: i128, days: i128) -> bool {
    age >= 0 && gib >= 0 && days >= 0
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
pub(crate) fn rate_is_admissible(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(shared: bool, migration: bool, completed: bool) -> bool[shared && migration && completed])
)]
pub(crate) fn migration_evidence_is_present(
    shared: bool,
    migration: bool,
    completed: bool,
) -> bool {
    shared && migration && completed
}

#[cfg_attr(flux, flux::sig(fn(migration: bool, completed: bool) -> bool[migration && completed]))]
pub(crate) fn migration_signals_are_eligible(migration: bool, completed: bool) -> bool {
    migration && completed
}

#[cfg_attr(
    flux,
    flux::sig(fn(shared: bool, expired: bool) -> bool[shared && expired])
)]
pub(crate) fn archive_evidence_is_present(shared: bool, expired: bool) -> bool {
    shared && expired
}

#[cfg_attr(flux, flux::sig(fn(expired: bool) -> bool[expired]))]
pub(crate) fn archive_expiry_is_eligible(expired: bool) -> bool {
    expired
}
