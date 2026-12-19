use inventory_assessment::ops::calendar::{CalendarDate, parse_date};
use inventory_assessment::ops::deadlines::{
    DeadlineBucket, DeadlineError, DeadlineReport, MAX_DEADLINE_SIGNALS, OperationalSignal,
    SignalState, assemble_deadlines,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const AS_OF: &str = "2031-04-05";

fn date(value: &str) -> CalendarDate {
    parse_date(value).expect("valid fixture date")
}

fn resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid fixture account"),
        region: Region::parse("us-east-1").expect("valid fixture region"),
        kind: Kind::parse("AWS::Test::Node").expect("valid fixture kind"),
        id: ResourceId::parse(id).expect("valid fixture resource id"),
    }
}

fn signal<'a>(
    resource_id: &str,
    state: SignalState,
    deadline: Option<&str>,
    source: &'a str,
) -> OperationalSignal<'a> {
    OperationalSignal {
        resource: resource(resource_id),
        state,
        date: deadline.map(date),
        source,
    }
}

fn report<'a>(signals: &'a [OperationalSignal<'a>]) -> DeadlineReport<'a> {
    assemble_deadlines(signals, date(AS_OF)).expect("bounded fixture assembles")
}

#[test]
fn public_boundary_exports_twelve_day_deadline_with_resource_and_origin() {
    let signals = [signal(
        "function-12",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:notice-12",
    )];
    let result = report(&signals);

    assert_eq!(result.pending.len(), 1);
    let entry = &result.pending[0];
    assert_eq!(entry.resource, &signals[0].resource);
    assert_eq!(entry.signal.source, "health:notice-12");
    assert_eq!(entry.date, date("2031-04-17"));
    assert_eq!(entry.days_remaining, 12);
    assert_eq!(entry.bucket, DeadlineBucket::Within30Days);
    assert_eq!(result.bucket_counts.within_30_days, 1);
    assert!(result.resolved.is_empty());
    assert!(result.unknown.is_empty());
}

#[test]
fn unknown_deadline_after_valid_report_stays_separate_without_stale_entry() {
    let valid = [signal(
        "function-valid",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:valid",
    )];
    let accepted = report(&valid);
    let missing = [signal(
        "function-unknown",
        SignalState::Pending,
        None,
        "health:missing-date",
    )];
    let adverse = report(&missing);

    assert_eq!(accepted.pending.len(), 1);
    assert_eq!(accepted.pending[0].days_remaining, 12);
    assert!(adverse.pending.is_empty());
    assert!(adverse.resolved.is_empty());
    assert_eq!(adverse.bucket_counts, Default::default());
    assert_eq!(adverse.unknown.len(), 1);
    assert_eq!(adverse.unknown[0].resource, &missing[0].resource);
    assert_eq!(adverse.unknown[0].signal.source, "health:missing-date");
    assert_eq!(
        adverse.unknown[0].reason,
        inventory_assessment::ops::deadlines::UnknownDeadlineReason::MissingDeadlineDate,
    );
}

#[test]
fn public_boundary_places_day_thirty_in_exactly_one_bucket() {
    let signals = [signal(
        "function-30",
        SignalState::Pending,
        Some("2031-05-05"),
        "health:boundary-30",
    )];
    let result = report(&signals);

    assert_eq!(result.pending.len(), 1);
    assert_eq!(result.pending[0].days_remaining, 30);
    assert_eq!(result.pending[0].bucket, DeadlineBucket::Within30Days);
    assert_eq!(result.bucket_counts.within_30_days, 1);
    assert_eq!(result.bucket_counts.overdue, 0);
    assert_eq!(result.bucket_counts.due_today, 0);
    assert_eq!(result.bucket_counts.days_31_to_60, 0);
    assert_eq!(result.bucket_counts.days_61_to_90, 0);
    assert_eq!(result.bucket_counts.days_91_to_180, 0);
    assert_eq!(result.bucket_counts.beyond_180_days, 0);
}

#[test]
fn public_api_covers_past_today_and_last_window_boundaries() {
    let signals = [
        signal(
            "function-past",
            SignalState::Pending,
            Some("2031-04-04"),
            "health:past",
        ),
        signal(
            "function-today",
            SignalState::Pending,
            Some("2031-04-05"),
            "health:today",
        ),
        signal(
            "function-31",
            SignalState::Pending,
            Some("2031-05-06"),
            "health:31",
        ),
        signal(
            "function-61",
            SignalState::Pending,
            Some("2031-06-05"),
            "health:61",
        ),
        signal(
            "function-91",
            SignalState::Pending,
            Some("2031-07-05"),
            "health:91",
        ),
        signal(
            "function-181",
            SignalState::Pending,
            Some("2031-10-03"),
            "health:181",
        ),
    ];
    let result = report(&signals);

    assert_eq!(result.pending.len(), 6);
    assert_eq!(result.pending[0].resource, &signals[0].resource);
    assert_eq!(result.pending[0].days_remaining, -1);
    assert_eq!(result.pending[0].bucket, DeadlineBucket::Overdue);
    assert_eq!(result.pending[1].resource, &signals[1].resource);
    assert_eq!(result.pending[1].days_remaining, 0);
    assert_eq!(result.pending[1].bucket, DeadlineBucket::DueToday);
    assert_eq!(result.pending[2].resource, &signals[2].resource);
    assert_eq!(result.pending[2].days_remaining, 31);
    assert_eq!(result.pending[2].bucket, DeadlineBucket::Days31To60);
    assert_eq!(result.pending[3].resource, &signals[3].resource);
    assert_eq!(result.pending[3].days_remaining, 61);
    assert_eq!(result.pending[3].bucket, DeadlineBucket::Days61To90);
    assert_eq!(result.pending[4].resource, &signals[4].resource);
    assert_eq!(result.pending[4].days_remaining, 91);
    assert_eq!(result.pending[4].bucket, DeadlineBucket::Days91To180);
    assert_eq!(result.pending[5].resource, &signals[5].resource);
    assert_eq!(result.pending[5].days_remaining, 181);
    assert_eq!(result.pending[5].bucket, DeadlineBucket::Beyond180Days);
    assert_eq!(result.bucket_counts.overdue, 1);
    assert_eq!(result.bucket_counts.due_today, 1);
    assert_eq!(result.bucket_counts.within_30_days, 0);
    assert_eq!(result.bucket_counts.days_31_to_60, 1);
    assert_eq!(result.bucket_counts.days_61_to_90, 1);
    assert_eq!(result.bucket_counts.days_91_to_180, 1);
    assert_eq!(result.bucket_counts.beyond_180_days, 1);
}

#[test]
fn public_api_preserves_all_signal_classes_for_one_resource() {
    let signals = [
        signal(
            "function-mixed",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:pending",
        ),
        signal(
            "function-mixed",
            SignalState::Resolved,
            Some("2031-04-18"),
            "health:resolved",
        ),
        signal(
            "function-mixed",
            SignalState::Unknown,
            None,
            "health:unknown",
        ),
    ];
    let result = report(&signals);

    assert_eq!(result.pending.len(), 1);
    assert_eq!(result.pending[0].signal.source, "health:pending");
    assert_eq!(result.pending[0].days_remaining, 12);
    assert_eq!(result.pending[0].bucket, DeadlineBucket::Within30Days);
    assert_eq!(result.resolved.len(), 1);
    assert_eq!(result.resolved[0].signal.source, "health:resolved");
    assert_eq!(result.unknown.len(), 1);
    assert_eq!(result.unknown[0].signal.source, "health:unknown");
    assert_eq!(
        result.unknown[0].reason,
        inventory_assessment::ops::deadlines::UnknownDeadlineReason::UnknownSignalState,
    );
    assert_eq!(result.bucket_counts.within_30_days, 1);
}

#[test]
fn public_api_orders_same_date_signals_for_stable_calendar_export() {
    let signals = [
        signal(
            "function-z",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:z",
        ),
        signal(
            "function-a",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:z",
        ),
        signal(
            "function-a",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:a",
        ),
    ];
    let result = report(&signals);

    let exported: Vec<(&ResourceKey, &str)> = result
        .pending
        .iter()
        .map(|entry| (entry.resource, entry.signal.source))
        .collect();
    assert_eq!(
        exported,
        vec![
            (&signals[2].resource, "health:a"),
            (&signals[1].resource, "health:z"),
            (&signals[0].resource, "health:z"),
        ]
    );
}

#[test]
fn public_api_rejects_more_than_the_bounded_signal_limit() {
    let signal = signal(
        "function-over-limit",
        SignalState::Pending,
        None,
        "health:limit",
    );
    let signals = vec![signal; MAX_DEADLINE_SIGNALS + 1];
    let result = assemble_deadlines(&signals, date(AS_OF));

    assert_eq!(
        result,
        Err(DeadlineError::InputLimitExceeded {
            actual: MAX_DEADLINE_SIGNALS + 1,
            limit: MAX_DEADLINE_SIGNALS,
        })
    );
}
