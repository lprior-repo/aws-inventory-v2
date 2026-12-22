#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wbackup06/flux_core.rs"]
mod backup_core;

#[flux::sig(fn(age: i128) -> bool[age >= backup_core::MIGRATION_AGE_THRESHOLD_DAYS])]
pub fn migration_backup_at_age_threshold(age: i128) -> bool {
    backup_core::age_meets_threshold(age, backup_core::MIGRATION_AGE_THRESHOLD_DAYS)
}

#[flux::sig(fn(age: i128) -> bool[age >= backup_core::ARCHIVE_AGE_THRESHOLD_DAYS])]
pub fn expired_ami_at_age_threshold(age: i128) -> bool {
    backup_core::age_meets_threshold(age, backup_core::ARCHIVE_AGE_THRESHOLD_DAYS)
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_age_at_boundary() -> bool {
    backup_core::age_meets_threshold(
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS,
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_age_below_boundary() -> bool {
    let result = backup_core::age_meets_threshold(
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS - 1,
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS,
    );
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_age_above_boundary() -> bool {
    backup_core::age_meets_threshold(
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS + 1,
        backup_core::MIGRATION_AGE_THRESHOLD_DAYS,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_age_31_satisfies_actual_policy() -> bool {
    backup_core::age_meets_threshold(31, backup_core::MIGRATION_AGE_THRESHOLD_DAYS)
}

#[flux::sig(fn() -> bool[true])]
pub fn archive_age_91_satisfies_actual_policy() -> bool {
    backup_core::age_meets_threshold(91, backup_core::ARCHIVE_AGE_THRESHOLD_DAYS)
}
#[flux::sig(fn(left: i128, right: i128) -> bool{result: result == true})]
pub fn max_lookback_preserves_both_bounds(left: i128, right: i128) -> bool {
    let maximum = backup_core::max_days(left, right);
    maximum >= left && maximum >= right
}

#[flux::sig(fn() -> bool[true])]
pub fn archive_age_at_boundary() -> bool {
    backup_core::age_meets_threshold(
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS,
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_age_below_boundary() -> bool {
    let result = backup_core::age_meets_threshold(
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS - 1,
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS,
    );
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_age_above_boundary() -> bool {
    backup_core::age_meets_threshold(
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS + 1,
        backup_core::ARCHIVE_AGE_THRESHOLD_DAYS,
    )
}

#[flux::sig(fn(observed: i128, caller: i128, policy: i128) -> bool[observed >= caller && observed >= policy])]
pub fn migration_lookback_enforces_both_bounds(observed: i128, caller: i128, policy: i128) -> bool {
    backup_core::lookback_is_sufficient(observed, caller, policy)
}
#[flux::sig(fn(observed: i128, caller: i128, policy: i128) -> bool[observed >= caller && observed >= policy])]
pub fn archive_lookback_enforces_both_bounds(observed: i128, caller: i128, policy: i128) -> bool {
    backup_core::lookback_is_sufficient(observed, caller, policy)
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_lookback_at_policy_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_lookback_below_policy_boundary() -> bool {
    let result = backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS - 1,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    );
    !result
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_lookback_above_policy_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_lookback_at_caller_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_lookback_below_caller_boundary() -> bool {
    let result = backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS,
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS,
    );
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_lookback_at_policy_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_lookback_below_policy_boundary() -> bool {
    let result = backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS - 1,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    );
    !result
}

#[flux::sig(fn() -> bool[true])]
pub fn archive_lookback_above_policy_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        0,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn archive_lookback_at_caller_boundary() -> bool {
    backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS,
    )
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_lookback_below_caller_boundary() -> bool {
    let result = backup_core::lookback_is_sufficient(
        backup_core::POLICY_LOOKBACK_DAYS,
        backup_core::POLICY_LOOKBACK_DAYS + 1,
        backup_core::POLICY_LOOKBACK_DAYS,
    );
    !result
}

#[flux::sig(fn(age: i128, gib: i128, days: i128) -> bool[age >= 0 && gib >= 0 && days >= 0])]
pub fn migration_quantities_are_admissible(age: i128, gib: i128, days: i128) -> bool {
    backup_core::quantities_are_admissible(age, gib, days)
}
#[flux::sig(fn(age: i128, gib: i128, days: i128) -> bool[age >= 0 && gib >= 0 && days >= 0])]
pub fn archive_quantities_are_admissible(age: i128, gib: i128, days: i128) -> bool {
    backup_core::quantities_are_admissible(age, gib, days)
}
#[flux::sig(fn(rate: i128) -> bool[rate >= 0])]
pub fn migration_rate_is_admissible(rate: i128) -> bool {
    backup_core::rate_is_admissible(rate)
}
#[flux::sig(fn(rate: i128) -> bool[rate >= 0])]
pub fn archive_rate_is_admissible(rate: i128) -> bool {
    backup_core::rate_is_admissible(rate)
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_zero_quantities_are_admissible() -> bool {
    backup_core::quantities_are_admissible(0, 0, 0)
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_zero_rate_is_admissible() -> bool {
    backup_core::rate_is_admissible(0)
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_zero_quantities_are_admissible() -> bool {
    backup_core::quantities_are_admissible(0, 0, 0)
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_zero_rate_is_admissible() -> bool {
    backup_core::rate_is_admissible(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_negative_age_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(-1, 0, 30);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_negative_gib_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(30, -1, 30);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_negative_days_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(30, 1, -1);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_negative_rate_is_rejected() -> bool {
    let result = backup_core::rate_is_admissible(-1);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_negative_age_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(-1, 0, 30);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_negative_gib_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(90, -1, 30);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_negative_days_is_rejected() -> bool {
    let result = backup_core::quantities_are_admissible(90, 1, -1);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_negative_rate_is_rejected() -> bool {
    let result = backup_core::rate_is_admissible(-1);
    !result
}

#[flux::sig(fn() -> bool[true])]
pub fn migration_shared_evidence_missing_is_rejected() -> bool {
    let result = backup_core::migration_evidence_is_present(false, true, true);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_purpose_missing_is_rejected() -> bool {
    let result = backup_core::migration_evidence_is_present(true, false, true);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_completion_missing_is_rejected() -> bool {
    let result = backup_core::migration_evidence_is_present(true, true, false);
    !result
}

#[flux::sig(fn(shared: bool, migration: bool, completed: bool) -> bool[shared && migration && completed])]
pub fn migration_requires_all_evidence(shared: bool, migration: bool, completed: bool) -> bool {
    backup_core::migration_evidence_is_present(shared, migration, completed)
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_shared_evidence_missing_is_rejected() -> bool {
    let result = backup_core::archive_evidence_is_present(false, true);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_expiry_missing_is_rejected() -> bool {
    let result = backup_core::archive_evidence_is_present(true, false);
    !result
}
#[flux::sig(fn(shared: bool, expired: bool) -> bool[shared && expired])]
pub fn archive_requires_expiry(shared: bool, expired: bool) -> bool {
    backup_core::archive_evidence_is_present(shared, expired)
}
#[flux::sig(fn(migration: bool, completed: bool) -> bool[migration && completed])]
pub fn migration_signals_must_both_be_true(migration: bool, completed: bool) -> bool {
    backup_core::migration_signals_are_eligible(migration, completed)
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_purpose_false_is_ineligible() -> bool {
    let result = backup_core::migration_signals_are_eligible(false, true);
    !result
}
#[flux::sig(fn() -> bool[true])]
pub fn migration_completion_false_is_ineligible() -> bool {
    let result = backup_core::migration_signals_are_eligible(true, false);
    !result
}
#[flux::sig(fn(expired: bool) -> bool[expired])]
pub fn archive_expiry_must_be_true(expired: bool) -> bool {
    backup_core::archive_expiry_is_eligible(expired)
}
#[flux::sig(fn() -> bool[true])]
pub fn archive_unexpired_is_ineligible() -> bool {
    let result = backup_core::archive_expiry_is_eligible(false);
    !result
}
