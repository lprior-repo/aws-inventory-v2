use time::{Duration, Month};

use crate::ops::calendar::parse_date;
use crate::ops::deadlines::{
    DeadlineBucket, DeadlineError, DeadlineReport, OperationalSignal, SignalState,
    UnknownDeadlineReason, assemble_deadlines,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const AS_OF: &str = "2031-04-05";
const SOURCE: &str = "ops:deadlines:fixture";

fn as_of() -> time::Date {
    parse_date(AS_OF).expect("as-of fixture is a valid ISO date")
}

fn date_after_as_of(days: i64) -> time::Date {
    let base = time::Date::from_calendar_date(2031, Month::April, 5).expect("valid calendar date");
    base + Duration::days(days)
}

fn resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account fixture"),
        region: Region::parse("us-east-1").expect("valid region fixture"),
        kind: Kind::parse("AWS::Test::Node").expect("valid kind fixture"),
        id: ResourceId::parse(id).expect("valid resource id fixture"),
    }
}

fn signal(
    resource_id: &str,
    state: SignalState,
    date: Option<time::Date>,
    source: &'static str,
) -> OperationalSignal<'static> {
    OperationalSignal {
        resource: resource(resource_id),
        state,
        date,
        source,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = if shifted >= 0 { shifted } else { shifted - 399 } / 400;
    let year_of_era = shifted - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_days(date: time::Date) -> i64 {
    let (year, month, day) = date.to_calendar_date();
    days_from_civil(i64::from(year), i64::from(u8::from(month)), i64::from(day))
}

fn assemble<'a>(signals: &'a [OperationalSignal<'a>]) -> DeadlineReport<'a> {
    assemble_deadlines(signals, as_of()).expect("bounded fixtures assemble successfully")
}

#[test]
fn checked_day_subtraction_preserves_i64_boundaries_and_recovers() {
    use super::decision::days_remaining;

    assert_eq!(days_remaining(0, i64::MIN), Some(i64::MIN));
    assert_eq!(days_remaining(0, i64::MIN + 1), Some(i64::MIN + 1));
    assert_eq!(days_remaining(0, i64::MAX - 1), Some(i64::MAX - 1));
    assert_eq!(days_remaining(0, i64::MAX), Some(i64::MAX));
    assert_eq!(days_remaining(1, i64::MIN), None);
    assert_eq!(days_remaining(-1, i64::MAX), None);
    assert_eq!(days_remaining(1, i64::MIN + 1), Some(i64::MIN));
    assert_eq!(days_remaining(-1, i64::MAX - 1), Some(i64::MAX));
}

#[test]
fn consumer_classifies_extreme_dates_and_recovers_after_unrepresentable_differences() {
    let cases = [
        (
            i64::MAX,
            parse_date("1969-12-30").expect("underflow date fixture"),
            -2,
            "underflow",
            None,
        ),
        (
            i64::MAX,
            parse_date("1969-12-31").expect("minimum near-miss date fixture"),
            -1,
            "minimum-near-miss",
            Some((i64::MIN, DeadlineBucket::Overdue)),
        ),
        (
            i64::MIN,
            parse_date("1969-12-31").expect("maximum near-miss date fixture"),
            -1,
            "maximum-near-miss",
            Some((i64::MAX, DeadlineBucket::Beyond180Days)),
        ),
        (
            i64::MIN,
            parse_date("1970-01-01").expect("overflow date fixture"),
            0,
            "overflow",
            None,
        ),
    ];
    for (as_of_day, date, deadline_day, id, expected) in cases {
        assert_eq!(civil_days(date), deadline_day);
        let signal = signal(id, SignalState::Pending, Some(date), SOURCE);
        match expected {
            Some((days_remaining, bucket)) => assert_eq!(
                super::classify_signal(&signal, as_of_day),
                super::ClassifiedSignal::Pending {
                    date,
                    days_remaining,
                    bucket,
                }
            ),
            None => assert_eq!(
                super::classify_signal(&signal, as_of_day),
                super::ClassifiedSignal::Unknown(
                    UnknownDeadlineReason::UnrepresentableDateDifference
                )
            ),
        }
    }
    let recovery_date = parse_date("1969-12-31").expect("recovery date fixture");
    let recovery = signal(
        "recovery",
        SignalState::Pending,
        Some(recovery_date),
        SOURCE,
    );
    assert_eq!(
        super::classify_signal(&recovery, i64::MIN + 1),
        super::ClassifiedSignal::Pending {
            date: recovery_date,
            days_remaining: i64::MAX - 1,
            bucket: DeadlineBucket::Beyond180Days,
        }
    );
}

#[test]
fn pre_epoch_deadline_days_match_civil_arithmetic() {
    let signals = [
        signal(
            "pre-epoch-1",
            SignalState::Pending,
            Some(date_after_as_of(-12)),
            SOURCE,
        ),
        signal(
            "pre-epoch-2",
            SignalState::Pending,
            Some(date_after_as_of(-1)),
            SOURCE,
        ),
    ];
    let report = assemble(&signals);

    assert_eq!(report.pending.len(), 2);
    for entry in &report.pending {
        let expected = civil_days(entry.date) - civil_days(as_of());
        assert_eq!(entry.days_remaining, expected);
        assert_eq!(entry.bucket, DeadlineBucket::Overdue);
    }
    assert_eq!(report.bucket_counts.overdue, 2);
    assert!(report.unknown.is_empty());
}

#[test]
fn pending_twelve_days_lands_first_window() {
    let signals = [signal(
        "deadline-12",
        SignalState::Pending,
        Some(date_after_as_of(12)),
        SOURCE,
    )];
    let report = assemble(&signals);

    assert_eq!(report.pending.len(), 1);
    let pending = &report.pending[0];
    assert_eq!(pending.days_remaining, 12);
    assert_eq!(pending.bucket, DeadlineBucket::Within30Days);
    assert_eq!(pending.date, date_after_as_of(12));
    assert_eq!(pending.signal.source, SOURCE);
    assert!(report.resolved.is_empty());
    assert!(report.unknown.is_empty());
    assert_eq!(report.bucket_counts.within_30_days, 1);
    assert_eq!(report.bucket_counts.due_today, 0);
    assert_eq!(report.bucket_counts.days_31_to_60, 0);
}

#[test]
fn uses_disjoint_day_buckets_and_separates_unknown() {
    let table: [(i64, DeadlineBucket); 12] = [
        (-1, DeadlineBucket::Overdue),
        (0, DeadlineBucket::DueToday),
        (1, DeadlineBucket::Within30Days),
        (12, DeadlineBucket::Within30Days),
        (30, DeadlineBucket::Within30Days),
        (31, DeadlineBucket::Days31To60),
        (60, DeadlineBucket::Days31To60),
        (61, DeadlineBucket::Days61To90),
        (90, DeadlineBucket::Days61To90),
        (91, DeadlineBucket::Days91To180),
        (180, DeadlineBucket::Days91To180),
        (181, DeadlineBucket::Beyond180Days),
    ];
    let mut signals: Vec<OperationalSignal<'static>> = table
        .iter()
        .map(|(days, _)| {
            signal(
                &format!("bucket-{days}"),
                SignalState::Pending,
                Some(date_after_as_of(*days)),
                SOURCE,
            )
        })
        .collect();
    signals.push(signal("unknown-1", SignalState::Pending, None, SOURCE));
    let report = assemble(&signals);

    assert_eq!(report.pending.len(), table.len());
    for entry in &report.pending {
        let days = entry.days_remaining;
        let expected = table
            .iter()
            .find(|(table_days, _)| *table_days == days)
            .map(|(_, bucket)| *bucket)
            .unwrap_or_else(|| panic!("days {days} must come from the fixture table"));
        assert_eq!(entry.bucket, expected, "days {days} lands in {expected:?}");
        assert_eq!(
            days,
            civil_days(entry.date) - civil_days(as_of()),
            "production days must agree with independent civil arithmetic"
        );
    }
    assert_eq!(report.bucket_counts.overdue, 1);
    assert_eq!(report.bucket_counts.due_today, 1);
    assert_eq!(report.bucket_counts.within_30_days, 3);
    assert_eq!(report.bucket_counts.days_31_to_60, 2);
    assert_eq!(report.bucket_counts.days_61_to_90, 2);
    assert_eq!(report.bucket_counts.days_91_to_180, 2);
    assert_eq!(report.bucket_counts.beyond_180_days, 1);
    assert_eq!(report.resolved.len(), 0);

    assert_eq!(report.unknown.len(), 1);
    let unknown = &report.unknown[0];
    assert_eq!(unknown.resource, &resource("unknown-1"));
    assert_eq!(
        unknown.reason,
        crate::ops::deadlines::UnknownDeadlineReason::MissingDeadlineDate
    );
    assert!(
        report
            .pending
            .iter()
            .all(|entry| entry.resource != unknown.resource),
        "unknown-date resources never receive a pending bucket"
    );
}

#[test]
fn boundary_days_land_in_exactly_one_bucket() {
    let signals = [
        signal(
            "boundary-30",
            SignalState::Pending,
            Some(date_after_as_of(30)),
            SOURCE,
        ),
        signal(
            "boundary-31",
            SignalState::Pending,
            Some(date_after_as_of(31)),
            SOURCE,
        ),
        signal(
            "boundary-0",
            SignalState::Pending,
            Some(date_after_as_of(0)),
            SOURCE,
        ),
    ];
    let report = assemble(&signals);

    let bucket_of = |id: &str| {
        report
            .pending
            .iter()
            .find(|entry| entry.resource.id == resource(id).id)
            .map(|entry| entry.bucket)
    };
    assert_eq!(bucket_of("boundary-30"), Some(DeadlineBucket::Within30Days));
    assert_eq!(bucket_of("boundary-31"), Some(DeadlineBucket::Days31To60));
    assert_eq!(bucket_of("boundary-0"), Some(DeadlineBucket::DueToday));

    let total = report.bucket_counts.overdue
        + report.bucket_counts.due_today
        + report.bucket_counts.within_30_days
        + report.bucket_counts.days_31_to_60
        + report.bucket_counts.days_61_to_90
        + report.bucket_counts.days_91_to_180
        + report.bucket_counts.beyond_180_days;
    assert_eq!(
        total,
        report.pending.len(),
        "every pending entry lands in one bucket"
    );
}

#[test]
fn resolved_signal_is_reported_resolved_without_pending_bucket() {
    let signals = [signal(
        "resolved-1",
        SignalState::Resolved,
        Some(date_after_as_of(12)),
        SOURCE,
    )];
    let report = assemble(&signals);

    assert!(report.pending.is_empty());
    assert!(report.unknown.is_empty());
    assert_eq!(report.resolved.len(), 1);
    assert_eq!(report.resolved[0].resource, &resource("resolved-1"));
    assert_eq!(report.bucket_counts, Default::default());
}

#[test]
fn unknown_date_after_valid_case_lists_separately_without_stale_pending() {
    let valid = [signal(
        "valid-12",
        SignalState::Pending,
        Some(date_after_as_of(12)),
        SOURCE,
    )];
    let accepted = assemble(&valid);
    assert_eq!(accepted.pending.len(), 1);

    let adverse = [signal(
        "adverse-unknown",
        SignalState::Pending,
        None,
        SOURCE,
    )];
    let rejected = assemble(&adverse);
    assert!(rejected.pending.is_empty());
    assert!(rejected.resolved.is_empty());
    assert_eq!(rejected.bucket_counts, Default::default());
    assert_eq!(rejected.unknown.len(), 1);
    assert_eq!(rejected.unknown[0].resource, &resource("adverse-unknown"));
}

#[test]
fn every_signal_keeps_its_own_classification_and_resource() {
    let signals = [
        signal(
            "earliest",
            SignalState::Pending,
            Some(date_after_as_of(30)),
            SOURCE,
        ),
        signal(
            "earliest",
            SignalState::Pending,
            Some(date_after_as_of(5)),
            SOURCE,
        ),
        signal("earliest", SignalState::Pending, None, SOURCE),
        signal(
            "superseded",
            SignalState::Resolved,
            Some(date_after_as_of(2)),
            SOURCE,
        ),
        signal(
            "superseded",
            SignalState::Pending,
            Some(date_after_as_of(3)),
            SOURCE,
        ),
        signal("mixed", SignalState::Resolved, None, SOURCE),
    ];
    let report = assemble(&signals);

    let pending_days: Vec<i64> = report
        .pending
        .iter()
        .map(|entry| entry.days_remaining)
        .collect();
    assert_eq!(pending_days, vec![3, 5, 30]);
    assert_eq!(report.pending.len(), 3);
    assert!(
        report
            .pending
            .iter()
            .all(|entry| entry.resource == &resource("earliest")
                || entry.resource == &resource("superseded"))
    );
    assert_eq!(report.resolved.len(), 2);
    assert_eq!(report.resolved[0].resource, &resource("mixed"));
    assert_eq!(report.resolved[1].resource, &resource("superseded"));
    assert_eq!(report.unknown.len(), 1);
    assert_eq!(report.unknown[0].resource, &resource("earliest"));
    assert_eq!(
        report.unknown[0].reason,
        crate::ops::deadlines::UnknownDeadlineReason::MissingDeadlineDate
    );
    assert_eq!(report.bucket_counts.within_30_days, 3);
    assert_eq!(report.bucket_counts.days_31_to_60, 0);
}

#[test]
fn resolved_and_unknown_on_one_resource_both_survive() {
    let signals = [
        signal(
            "coexist",
            SignalState::Resolved,
            Some(date_after_as_of(10)),
            "source-a",
        ),
        signal("coexist", SignalState::Pending, None, "source-b"),
    ];
    let report = assemble(&signals);

    assert!(report.pending.is_empty());
    assert_eq!(report.resolved.len(), 1);
    assert_eq!(report.resolved[0].resource, &resource("coexist"));
    assert_eq!(report.unknown.len(), 1);
    assert_eq!(report.unknown[0].resource, &resource("coexist"));
    assert_eq!(report.bucket_counts, Default::default());
}

#[test]
fn pending_entries_are_date_ordered_for_calendar_export() {
    let signals = [
        signal(
            "export-60",
            SignalState::Pending,
            Some(date_after_as_of(60)),
            SOURCE,
        ),
        signal(
            "export-12",
            SignalState::Pending,
            Some(date_after_as_of(12)),
            SOURCE,
        ),
        signal(
            "export-0",
            SignalState::Pending,
            Some(date_after_as_of(0)),
            SOURCE,
        ),
    ];
    let report = assemble(&signals);

    let days: Vec<i64> = report
        .pending
        .iter()
        .map(|entry| entry.days_remaining)
        .collect();
    assert_eq!(days, vec![0, 12, 60]);
}

#[test]
fn signal_limit_is_enforced() {
    let signals: Vec<OperationalSignal<'static>> = (0
        ..=crate::ops::deadlines::MAX_DEADLINE_SIGNALS)
        .map(|index| {
            signal(
                &format!("limit-{index}"),
                SignalState::Pending,
                Some(date_after_as_of(10)),
                SOURCE,
            )
        })
        .collect();
    let report = assemble_deadlines(&signals, as_of());
    assert_eq!(
        report,
        Err(DeadlineError::InputLimitExceeded {
            actual: crate::ops::deadlines::MAX_DEADLINE_SIGNALS + 1,
            limit: crate::ops::deadlines::MAX_DEADLINE_SIGNALS,
        })
    );

    let accepted = assemble_deadlines(
        &signals[..crate::ops::deadlines::MAX_DEADLINE_SIGNALS],
        as_of(),
    )
    .expect("the maximum bounded input yields a complete report");
    assert_eq!(
        accepted.pending.len(),
        crate::ops::deadlines::MAX_DEADLINE_SIGNALS
    );
    assert_eq!(
        accepted.bucket_counts.within_30_days,
        crate::ops::deadlines::MAX_DEADLINE_SIGNALS
    );
    assert!(accepted.resolved.is_empty());
    assert!(accepted.unknown.is_empty());
}

#[test]
fn empty_input_produces_empty_report() {
    let report = assemble(&[]);
    assert!(report.pending.is_empty());
    assert!(report.resolved.is_empty());
    assert!(report.unknown.is_empty());
    assert_eq!(report.bucket_counts, Default::default());
}

#[test]
fn unknown_signal_state_stays_separate_even_with_a_published_date() {
    let signals = [signal(
        "unknown-state",
        SignalState::Unknown,
        Some(date_after_as_of(12)),
        "source-unknown",
    )];
    let report = assemble(&signals);

    assert!(report.pending.is_empty());
    assert!(report.resolved.is_empty());
    assert_eq!(report.bucket_counts, Default::default());
    assert_eq!(report.unknown.len(), 1);
    assert_eq!(
        report.unknown[0].reason,
        crate::ops::deadlines::UnknownDeadlineReason::UnknownSignalState
    );
    assert_eq!(report.unknown[0].signal.source, "source-unknown");
}
