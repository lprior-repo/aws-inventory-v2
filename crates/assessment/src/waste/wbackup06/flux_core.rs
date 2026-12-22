#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub(crate) const MIGRATION_AGE_THRESHOLD_DAYS: i128 = 30;
#[cfg(not(inventory_verus))]
pub(crate) const ARCHIVE_AGE_THRESHOLD_DAYS: i128 = 90;
#[cfg(not(inventory_verus))]
pub(crate) const POLICY_LOOKBACK_DAYS: i128 = 30;
#[cfg(inventory_verus)]
verus! {
    pub open const MIGRATION_AGE_THRESHOLD_DAYS: i128 = 30;
    pub open const ARCHIVE_AGE_THRESHOLD_DAYS: i128 = 90;
    pub open const POLICY_LOOKBACK_DAYS: i128 = 30;
    pub open spec fn max_days_spec(left: i128, right: i128) -> i128 {
        if left > right { left } else { right }
    }
    pub open spec fn age_meets_threshold_spec(age: i128, threshold: i128) -> bool { age >= threshold }
    pub open spec fn lookback_is_sufficient_spec(observed: i128, caller: i128, policy: i128) -> bool {
        observed >= caller && observed >= policy
    }
    pub open spec fn quantities_are_admissible_spec(age: i128, gib: i128, days: i128) -> bool {
        age >= 0 && gib >= 0 && days >= 0
    }
    pub open spec fn rate_is_admissible_spec(rate: i128) -> bool { rate >= 0 }
    pub open spec fn migration_evidence_is_present_spec(shared: bool, migration: bool, completed: bool) -> bool {
        shared && migration && completed
    }
    pub open spec fn migration_signals_are_eligible_spec(migration: bool, completed: bool) -> bool {
        migration && completed
    }
    pub open spec fn archive_evidence_is_present_spec(shared: bool, expired: bool) -> bool { shared && expired }
    pub open spec fn archive_expiry_is_eligible_spec(expired: bool) -> bool { expired }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == max_days_spec(left, right)))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> i128{result: (left >= right && result == left) || (right > left && result == right)}))]
pub(crate) fn max_days(left: i128, right: i128) -> i128 {
    if left > right { left } else { right }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == age_meets_threshold_spec(age, threshold)))]
#[cfg_attr(flux, flux::sig(fn(age: i128, threshold: i128) -> bool{result: result == (age >= threshold)}))]
pub(crate) fn age_meets_threshold(age: i128, threshold: i128) -> bool {
    age >= threshold
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == lookback_is_sufficient_spec(observed, caller, policy)))]
#[cfg_attr(flux, flux::sig(fn(observed: i128, caller: i128, policy: i128) -> bool{result: result == (observed >= caller && observed >= policy)}))]
pub(crate) fn lookback_is_sufficient(observed: i128, caller: i128, policy: i128) -> bool {
    observed >= max_days(caller, policy)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_are_admissible_spec(age, gib, days)))]
#[cfg_attr(flux, flux::sig(fn(age: i128, gib: i128, days: i128) -> bool{result: result == (age >= 0 && gib >= 0 && days >= 0)}))]
pub(crate) fn quantities_are_admissible(age: i128, gib: i128, days: i128) -> bool {
    age >= 0 && gib >= 0 && days >= 0
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == rate_is_admissible_spec(rate)))]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool{result: result == (rate >= 0)}))]
pub(crate) fn rate_is_admissible(rate: i128) -> bool {
    rate >= 0
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == migration_evidence_is_present_spec(shared, migration, completed)))]
#[cfg_attr(flux, flux::sig(fn(shared: bool, migration: bool, completed: bool) -> bool{result: result == (shared && migration && completed)}))]
pub(crate) fn migration_evidence_is_present(
    shared: bool,
    migration: bool,
    completed: bool,
) -> bool {
    shared && migration && completed
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == migration_signals_are_eligible_spec(migration, completed)))]
#[cfg_attr(flux, flux::sig(fn(migration: bool, completed: bool) -> bool{result: result == (migration && completed)}))]
pub(crate) fn migration_signals_are_eligible(migration: bool, completed: bool) -> bool {
    migration && completed
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == archive_evidence_is_present_spec(shared, expired)))]
#[cfg_attr(flux, flux::sig(fn(shared: bool, expired: bool) -> bool{result: result == (shared && expired)}))]
pub(crate) fn archive_evidence_is_present(shared: bool, expired: bool) -> bool {
    shared && expired
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == archive_expiry_is_eligible_spec(expired)))]
#[cfg_attr(flux, flux::sig(fn(expired: bool) -> bool{result: result == expired}))]
pub(crate) fn archive_expiry_is_eligible(expired: bool) -> bool {
    expired
}
