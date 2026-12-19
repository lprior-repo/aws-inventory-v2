use super::{DeadlineBucket, decision::classify_bucket};

#[kani::proof]
#[kani::unwind(1)]
fn bounded_deadline_days_have_exactly_one_expected_bucket() {
    let days: i16 = kani::any();
    kani::assume((-1..=181).contains(&days));
    let days = i64::from(days);
    let bucket = classify_bucket(days);
    let overdue = days < 0;
    let due_today = days == 0;
    let within_30 = 1 <= days && days <= 30;
    let days_31_to_60 = 31 <= days && days <= 60;
    let days_61_to_90 = 61 <= days && days <= 90;
    let days_91_to_180 = 91 <= days && days <= 180;
    let beyond_180 = days > 180;

    assert_eq!(
        bucket,
        if overdue {
            DeadlineBucket::Overdue
        } else if due_today {
            DeadlineBucket::DueToday
        } else if within_30 {
            DeadlineBucket::Within30Days
        } else if days_31_to_60 {
            DeadlineBucket::Days31To60
        } else if days_61_to_90 {
            DeadlineBucket::Days61To90
        } else if days_91_to_180 {
            DeadlineBucket::Days91To180
        } else {
            DeadlineBucket::Beyond180Days
        }
    );
    assert_eq!(
        overdue as u8
            + due_today as u8
            + within_30 as u8
            + days_31_to_60 as u8
            + days_61_to_90 as u8
            + days_91_to_180 as u8
            + beyond_180 as u8,
        1
    );

    kani::cover!(days == -1 && bucket == DeadlineBucket::Overdue);
    kani::cover!(days == 0 && bucket == DeadlineBucket::DueToday);
    kani::cover!(days == 1 && bucket == DeadlineBucket::Within30Days);
    kani::cover!(days == 30 && bucket == DeadlineBucket::Within30Days);
    kani::cover!(days == 31 && bucket == DeadlineBucket::Days31To60);
    kani::cover!(days == 60 && bucket == DeadlineBucket::Days31To60);
    kani::cover!(days == 61 && bucket == DeadlineBucket::Days61To90);
    kani::cover!(days == 90 && bucket == DeadlineBucket::Days61To90);
    kani::cover!(days == 91 && bucket == DeadlineBucket::Days91To180);
    kani::cover!(days == 180 && bucket == DeadlineBucket::Days91To180);
    kani::cover!(days == 181 && bucket == DeadlineBucket::Beyond180Days);
}

#[kani::proof]
fn full_width_deadline_days_have_exactly_one_expected_bucket() {
    let days: i64 = kani::any();
    let bucket = classify_bucket(days);
    let overdue = days < 0;
    let due_today = days == 0;
    let within_30 = 1 <= days && days <= 30;
    let days_31_to_60 = 31 <= days && days <= 60;
    let days_61_to_90 = 61 <= days && days <= 90;
    let days_91_to_180 = 91 <= days && days <= 180;
    let beyond_180 = days > 180;

    assert_eq!(bucket == DeadlineBucket::Overdue, overdue);
    assert_eq!(bucket == DeadlineBucket::DueToday, due_today);
    assert_eq!(bucket == DeadlineBucket::Within30Days, within_30);
    assert_eq!(bucket == DeadlineBucket::Days31To60, days_31_to_60);
    assert_eq!(bucket == DeadlineBucket::Days61To90, days_61_to_90);
    assert_eq!(bucket == DeadlineBucket::Days91To180, days_91_to_180);
    assert_eq!(bucket == DeadlineBucket::Beyond180Days, beyond_180);
    assert_eq!(
        overdue as u8
            + due_today as u8
            + within_30 as u8
            + days_31_to_60 as u8
            + days_61_to_90 as u8
            + days_91_to_180 as u8
            + beyond_180 as u8,
        1
    );
    kani::cover!(days == i64::MIN && bucket == DeadlineBucket::Overdue);
    kani::cover!(days == i64::MAX && bucket == DeadlineBucket::Beyond180Days);
    kani::cover!(days == -2 && bucket == DeadlineBucket::Overdue);
    kani::cover!(days == 182 && bucket == DeadlineBucket::Beyond180Days);
}
