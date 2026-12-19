#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/ops/deadlines/decision.rs"]
mod deadline_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use deadline_decision::{
        DeadlineBucket, DeadlineClass, SignalState, UnknownDeadlineReason, bucket_from_days,
        classify_bucket, classify_deadline, classify_deadline_spec, days_remaining,
    };

    fn day_twelve_is_in_first_window()
        ensures bucket_from_days(12) == DeadlineBucket::Within30Days
    {
        let bucket = classify_bucket(12);
        assert(bucket == bucket_from_days(12));
        assert(bucket_from_days(12) == DeadlineBucket::Within30Days);
    }

    fn day_thirty_is_in_first_window()
        ensures bucket_from_days(30) == DeadlineBucket::Within30Days
    {
        let bucket = classify_bucket(30);
        assert(bucket == bucket_from_days(30));
        assert(bucket_from_days(30) == DeadlineBucket::Within30Days);
    }

    fn day_thirty_one_is_in_second_window()
        ensures bucket_from_days(31) == DeadlineBucket::Days31To60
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
        ensures classify_deadline_spec(SignalState::Pending, None) == DeadlineClass::Unknown(
            UnknownDeadlineReason::MissingDeadlineDate,
        )
    {
        let classification = classify_deadline(SignalState::Pending, None);
        assert(classification == DeadlineClass::Unknown(UnknownDeadlineReason::MissingDeadlineDate));
    }

    fn unknown_signal_state_never_becomes_pending()
        ensures classify_deadline_spec(SignalState::Unknown, None)
            == DeadlineClass::Unknown(UnknownDeadlineReason::UnknownSignalState)
    {
        let classification = classify_deadline(SignalState::Unknown, None);
        assert(classification == DeadlineClass::Unknown(UnknownDeadlineReason::UnknownSignalState));
    }

    fn resolved_signal_stays_resolved()
        ensures classify_deadline_spec(SignalState::Resolved, None) == DeadlineClass::Resolved
    {
        let classification = classify_deadline(SignalState::Resolved, None);
        assert(classification == DeadlineClass::Resolved);
    }

    fn day_boundaries_land_in_expected_buckets()
        ensures
            bucket_from_days(0) == DeadlineBucket::DueToday,
            bucket_from_days(1) == DeadlineBucket::Within30Days,
            bucket_from_days(60) == DeadlineBucket::Days31To60,
            bucket_from_days(90) == DeadlineBucket::Days61To90,
            bucket_from_days(180) == DeadlineBucket::Days91To180,
            bucket_from_days(181) == DeadlineBucket::Beyond180Days,
    {
        assert(classify_bucket(0) == bucket_from_days(0));
        assert(classify_bucket(1) == bucket_from_days(1));
        assert(classify_bucket(60) == bucket_from_days(60));
        assert(classify_bucket(90) == bucket_from_days(90));
        assert(classify_bucket(180) == bucket_from_days(180));
        assert(classify_bucket(181) == bucket_from_days(181));
    }

    fn days_remaining_matches_difference(as_of_epoch_day: i64, deadline_epoch_day: i64)
        requires i64::MIN as int <= deadline_epoch_day as int - as_of_epoch_day as int
            <= i64::MAX as int,
        ensures Some(days_remaining(as_of_epoch_day, deadline_epoch_day))
            == Some((deadline_epoch_day - as_of_epoch_day) as i64),
    {
        let days = days_remaining(as_of_epoch_day, deadline_epoch_day);
        assert(days == Some((deadline_epoch_day - as_of_epoch_day) as i64));
    }

    fn overdue_day_is_outside_first_window()
        ensures bucket_from_days(-1) == DeadlineBucket::Overdue
    {
        assert(classify_bucket(-1) == bucket_from_days(-1));
        assert(bucket_from_days(-1) == DeadlineBucket::Overdue);
    }

    fn main() {}
}
