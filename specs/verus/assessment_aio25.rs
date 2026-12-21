#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/ops/deadlines/decision.rs"]
mod deadline_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use deadline_decision::{
    DeadlineBucket,
    DeadlineClass,
    SignalState,
    bucket_from_days,
    classify_bucket,
    classify_deadline,
    classify_deadline_spec,
};

fn day_twelve_is_in_first_window()
    ensures
        bucket_from_days(12) == DeadlineBucket::Within30Days,
{
    let bucket = classify_bucket(12);
    assert(bucket == bucket_from_days(12));
    assert(bucket_from_days(12) == DeadlineBucket::Within30Days);
}

fn day_thirty_is_in_first_window()
    ensures
        bucket_from_days(30) == DeadlineBucket::Within30Days,
{
    let bucket = classify_bucket(30);
    assert(bucket == bucket_from_days(30));
    assert(bucket_from_days(30) == DeadlineBucket::Within30Days);
}

fn day_thirty_one_is_in_second_window()
    ensures
        bucket_from_days(31) == DeadlineBucket::Days31To60,
{
    let bucket = classify_bucket(31);
    assert(bucket == bucket_from_days(31));
    assert(bucket_from_days(31) == DeadlineBucket::Days31To60);
}

fn every_day_is_in_exactly_one_bucket(days: i64) -> (bucket: DeadlineBucket)
    ensures
        (bucket == DeadlineBucket::Overdue) == (days < 0),
        (bucket == DeadlineBucket::DueToday) == (days == 0),
        (bucket == DeadlineBucket::Within30Days) == (1 <= days && days <= 30),
        (bucket == DeadlineBucket::Days31To60) == (31 <= days && days <= 60),
        (bucket == DeadlineBucket::Days61To90) == (61 <= days && days <= 90),
        (bucket == DeadlineBucket::Days91To180) == (91 <= days && days <= 180),
        (bucket == DeadlineBucket::Beyond180Days) == (days > 180),
{
    classify_bucket(days)
}

fn missing_pending_date_is_unknown()
    ensures
        classify_deadline_spec(SignalState::Pending, None) == DeadlineClass::Unknown,
{
    let classification = classify_deadline(SignalState::Pending, None);
    assert(classification == DeadlineClass::Unknown);
}

fn unknown_signal_state_never_becomes_pending()
    ensures
        classify_deadline_spec(SignalState::Unknown, Some(12)) == DeadlineClass::Unknown,
{
    let classification = classify_deadline(SignalState::Unknown, Some(12));
    assert(classification == DeadlineClass::Unknown);
}

fn exact_checked_subtraction_boundaries() {
    let min = deadline_decision::days_remaining(0, i64::MIN);
    let max = deadline_decision::days_remaining(0, i64::MAX);
    let under = deadline_decision::days_remaining(1, i64::MIN);
    let over = deadline_decision::days_remaining(-1, i64::MAX);
    assert(min == Some(i64::MIN));
    assert(max == Some(i64::MAX));
    assert(under == None);
    assert(over == None);
}

fn main() {
}

} // verus!
