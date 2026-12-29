#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use inventory_assessment::ops::calendar::{CalendarDate, parse_date};
use inventory_assessment::ops::deadlines::{
    DeadlineBucket, DeadlineCalendar, DeadlineCalendarEntry, DeadlineError, DeadlineReport,
    MAX_DEADLINE_SIGNALS, OperationalSignal, SignalState, assemble_deadlines,
    export_deadline_calendar,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const AS_OF: &str = "2031-04-05";

fn date(value: &str) -> Result<CalendarDate, Box<dyn Error>> {
    Ok(parse_date(value)?)
}

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Test::Node")?,
        id: ResourceId::parse(id)?,
    })
}

fn signal<'a>(
    resource_id: &str,
    state: SignalState,
    deadline: Option<&str>,
    source: &'a str,
) -> Result<OperationalSignal<'a>, Box<dyn Error>> {
    Ok(OperationalSignal {
        resource: resource(resource_id)?,
        state,
        date: deadline.map(date).transpose()?,
        source,
    })
}

fn report<'a>(signals: &'a [OperationalSignal<'a>]) -> Result<DeadlineReport<'a>, Box<dyn Error>> {
    Ok(assemble_deadlines(signals, date(AS_OF)?)?)
}

fn item<T>(items: &[T], index: usize) -> Result<&T, Box<dyn Error>> {
    items
        .get(index)
        .ok_or_else(|| std::io::Error::other("missing expected fixture item").into())
}

fn entry<'a>(
    items: &'a [DeadlineCalendarEntry<'a>],
    index: usize,
) -> Result<&'a DeadlineCalendarEntry<'a>, Box<dyn Error>> {
    items
        .get(index)
        .ok_or_else(|| std::io::Error::other("missing expected calendar entry").into())
}

fn signal_at<'a>(
    signals: &'a [OperationalSignal<'a>],
    index: usize,
) -> Result<&'a OperationalSignal<'a>, Box<dyn Error>> {
    signals
        .get(index)
        .ok_or_else(|| std::io::Error::other("missing expected fixture signal").into())
}

type TestResult = Result<(), Box<dyn Error>>;

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(std::io::Error::other("assertion failed").into());
        }
    }};
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) => {
                if left != right {
                    return Err(std::io::Error::other(format!(
                        "assertion failed: left={left:?}, right={right:?}"
                    ))
                    .into());
                }
            }
        }
    };
}

#[test]
fn public_boundary_exports_twelve_day_deadline_with_resource_and_origin() -> TestResult {
    let signals = [signal(
        "function-12",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:notice-12",
    )?];
    let result = report(&signals)?;

    ensure_eq!(result.pending.len(), 1);
    let entry = item(&result.pending, 0)?;
    ensure_eq!(entry.resource, &signal_at(&signals, 0)?.resource);
    ensure_eq!(entry.signal.source, "health:notice-12");
    ensure_eq!(entry.date, date("2031-04-17")?);
    ensure_eq!(entry.days_remaining, 12);
    ensure_eq!(entry.bucket, DeadlineBucket::Within30Days);
    ensure_eq!(result.bucket_counts.within_30_days, 1);
    ensure!(result.resolved.is_empty());
    ensure!(result.unknown.is_empty());
    Ok(())
}

#[test]
fn unknown_deadline_after_valid_report_stays_separate_without_stale_entry() -> TestResult {
    let valid = [signal(
        "function-valid",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:valid",
    )?];
    let accepted = report(&valid)?;
    let missing = [signal(
        "function-unknown",
        SignalState::Pending,
        None,
        "health:missing-date",
    )?];
    let adverse = report(&missing)?;
    ensure_eq!(accepted.pending.len(), 1);
    ensure_eq!(item(&accepted.pending, 0)?.days_remaining, 12);
    ensure!(adverse.pending.is_empty());
    ensure!(adverse.resolved.is_empty());
    ensure_eq!(adverse.bucket_counts, Default::default());
    ensure_eq!(adverse.unknown.len(), 1);
    ensure_eq!(
        item(&adverse.unknown, 0)?.resource,
        &signal_at(&missing, 0)?.resource
    );
    ensure_eq!(
        item(&adverse.unknown, 0)?.signal.source,
        "health:missing-date"
    );
    ensure_eq!(
        item(&adverse.unknown, 0)?.reason,
        inventory_assessment::ops::deadlines::UnknownDeadlineReason::MissingDeadlineDate,
    );
    Ok(())
}

#[test]
fn public_boundary_places_day_thirty_in_exactly_one_bucket() -> TestResult {
    let signals = [signal(
        "function-30",
        SignalState::Pending,
        Some("2031-05-05"),
        "health:boundary-30",
    )?];
    let result = report(&signals)?;

    ensure_eq!(result.pending.len(), 1);
    ensure_eq!(item(&result.pending, 0)?.days_remaining, 30);
    ensure_eq!(
        item(&result.pending, 0)?.bucket,
        DeadlineBucket::Within30Days
    );
    ensure_eq!(result.bucket_counts.within_30_days, 1);
    ensure_eq!(result.bucket_counts.overdue, 0);
    ensure_eq!(result.bucket_counts.due_today, 0);
    ensure_eq!(result.bucket_counts.days_31_to_60, 0);
    ensure_eq!(result.bucket_counts.days_61_to_90, 0);
    ensure_eq!(result.bucket_counts.days_91_to_180, 0);
    ensure_eq!(result.bucket_counts.beyond_180_days, 0);
    Ok(())
}

#[test]
fn public_api_covers_past_today_and_last_window_boundaries() -> TestResult {
    let signals = [
        signal(
            "function-past",
            SignalState::Pending,
            Some("2031-04-04"),
            "health:past",
        )?,
        signal(
            "function-today",
            SignalState::Pending,
            Some("2031-04-05"),
            "health:today",
        )?,
        signal(
            "function-31",
            SignalState::Pending,
            Some("2031-05-06"),
            "health:31",
        )?,
        signal(
            "function-61",
            SignalState::Pending,
            Some("2031-06-05"),
            "health:61",
        )?,
        signal(
            "function-91",
            SignalState::Pending,
            Some("2031-07-05"),
            "health:91",
        )?,
        signal(
            "function-181",
            SignalState::Pending,
            Some("2031-10-03"),
            "health:181",
        )?,
    ];
    let result = report(&signals)?;
    ensure_eq!(result.pending.len(), 6);
    ensure_eq!(
        item(&result.pending, 0)?.resource,
        &signal_at(&signals, 0)?.resource
    );
    ensure_eq!(item(&result.pending, 0)?.days_remaining, -1);
    ensure_eq!(item(&result.pending, 0)?.bucket, DeadlineBucket::Overdue);
    ensure_eq!(
        item(&result.pending, 1)?.resource,
        &signal_at(&signals, 1)?.resource
    );
    ensure_eq!(item(&result.pending, 1)?.days_remaining, 0);
    ensure_eq!(item(&result.pending, 1)?.bucket, DeadlineBucket::DueToday);
    ensure_eq!(
        item(&result.pending, 2)?.resource,
        &signal_at(&signals, 2)?.resource
    );
    ensure_eq!(item(&result.pending, 2)?.days_remaining, 31);
    ensure_eq!(item(&result.pending, 2)?.bucket, DeadlineBucket::Days31To60);
    ensure_eq!(
        item(&result.pending, 3)?.resource,
        &signal_at(&signals, 3)?.resource
    );
    ensure_eq!(item(&result.pending, 3)?.days_remaining, 61);
    ensure_eq!(item(&result.pending, 3)?.bucket, DeadlineBucket::Days61To90);
    ensure_eq!(
        item(&result.pending, 4)?.resource,
        &signal_at(&signals, 4)?.resource
    );
    ensure_eq!(item(&result.pending, 4)?.days_remaining, 91);
    ensure_eq!(
        item(&result.pending, 4)?.bucket,
        DeadlineBucket::Days91To180
    );
    ensure_eq!(
        item(&result.pending, 5)?.resource,
        &signal_at(&signals, 5)?.resource
    );
    ensure_eq!(item(&result.pending, 5)?.days_remaining, 181);
    ensure_eq!(
        item(&result.pending, 5)?.bucket,
        DeadlineBucket::Beyond180Days
    );
    ensure_eq!(result.bucket_counts.overdue, 1);
    ensure_eq!(result.bucket_counts.due_today, 1);
    ensure_eq!(result.bucket_counts.within_30_days, 0);
    ensure_eq!(result.bucket_counts.days_31_to_60, 1);
    ensure_eq!(result.bucket_counts.days_61_to_90, 1);
    ensure_eq!(result.bucket_counts.days_91_to_180, 1);
    ensure_eq!(result.bucket_counts.beyond_180_days, 1);
    Ok(())
}

#[test]
fn public_api_preserves_all_signal_classes_for_one_resource() -> TestResult {
    let signals = [
        signal(
            "function-mixed",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:pending",
        )?,
        signal(
            "function-mixed",
            SignalState::Resolved,
            Some("2031-04-18"),
            "health:resolved",
        )?,
        signal(
            "function-mixed",
            SignalState::Unknown,
            None,
            "health:unknown",
        )?,
    ];
    let result = report(&signals)?;

    ensure_eq!(result.pending.len(), 1);
    ensure_eq!(item(&result.pending, 0)?.signal.source, "health:pending");
    ensure_eq!(item(&result.pending, 0)?.days_remaining, 12);
    ensure_eq!(
        item(&result.pending, 0)?.bucket,
        DeadlineBucket::Within30Days
    );
    ensure_eq!(result.resolved.len(), 1);
    ensure_eq!(item(&result.resolved, 0)?.signal.source, "health:resolved");
    ensure_eq!(result.unknown.len(), 1);
    ensure_eq!(item(&result.unknown, 0)?.signal.source, "health:unknown");
    ensure_eq!(
        item(&result.unknown, 0)?.reason,
        inventory_assessment::ops::deadlines::UnknownDeadlineReason::UnknownSignalState,
    );
    ensure_eq!(result.bucket_counts.within_30_days, 1);
    Ok(())
}

#[test]
fn public_api_orders_same_date_signals_for_stable_calendar_export() -> TestResult {
    let signals = [
        signal(
            "function-z",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:z",
        )?,
        signal(
            "function-a",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:z",
        )?,
        signal(
            "function-a",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:a",
        )?,
    ];
    let result = report(&signals)?;
    let exported: Vec<(&ResourceKey, &str)> = result
        .pending
        .iter()
        .map(|entry| (entry.resource, entry.signal.source))
        .collect();
    ensure_eq!(
        exported,
        vec![
            (&signal_at(&signals, 2)?.resource, "health:a"),
            (&signal_at(&signals, 1)?.resource, "health:z"),
            (&signal_at(&signals, 0)?.resource, "health:z"),
        ]
    );
    Ok(())
}

#[test]
fn public_api_rejects_more_than_the_bounded_signal_limit() -> TestResult {
    let signals = (0..=MAX_DEADLINE_SIGNALS)
        .map(|_| {
            signal(
                "function-over-limit",
                SignalState::Pending,
                None,
                "health:limit",
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let result = assemble_deadlines(&signals, date(AS_OF)?);

    ensure_eq!(
        result,
        Err(DeadlineError::InputLimitExceeded {
            actual: MAX_DEADLINE_SIGNALS + 1,
            limit: MAX_DEADLINE_SIGNALS,
        })
    );
    Ok(())
}

fn export<'a>(
    signals: &'a [OperationalSignal<'a>],
) -> Result<DeadlineCalendar<'a>, Box<dyn Error>> {
    Ok(export_deadline_calendar(signals, date(AS_OF)?)?)
}

#[test]
fn export_boundary_exports_twelve_day_pending_entry_with_resource_and_origin() -> TestResult {
    let signals = [signal(
        "function-export-12",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:export-12",
    )?];
    let calendar = export(&signals)?;

    ensure_eq!(calendar.dated().len(), 1);
    let entry = entry(calendar.dated(), 0)?;
    ensure_eq!(entry.date, date("2031-04-17")?);
    ensure_eq!(entry.days_remaining, 12);
    ensure_eq!(entry.bucket, DeadlineBucket::Within30Days);
    ensure_eq!(entry.resource, &signal_at(&signals, 0)?.resource);
    ensure_eq!(entry.source, "health:export-12");
    ensure!(calendar.undated_source_ids().is_empty());
    Ok(())
}

#[test]
fn export_boundary_unknown_only_replacement_clears_prior_dated_entries() -> TestResult {
    let valid = [signal(
        "function-export-valid",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:export-valid",
    )?];
    let missing = [signal(
        "function-export-unknown",
        SignalState::Pending,
        None,
        "health:export-missing-date",
    )?];
    let mut accepted = export(&valid)?;
    ensure_eq!(accepted.dated().len(), 1);
    ensure_eq!(item(accepted.dated(), 0)?.days_remaining, 12);

    accepted.replace_from_signals(&missing, date(AS_OF)?)?;

    ensure!(accepted.dated().is_empty());
    ensure_eq!(accepted.undated_source_ids().len(), 1);
    ensure_eq!(
        *item(accepted.undated_source_ids(), 0)?,
        "health:export-missing-date"
    );
    Ok(())
}

#[test]
fn export_boundary_recovers_fresh_dates_after_unknown_only_export() -> TestResult {
    let missing = [signal(
        "function-export-recovered",
        SignalState::Pending,
        None,
        "health:export-recovered-missing",
    )?];
    let recovered = [signal(
        "function-export-recovered",
        SignalState::Pending,
        Some("2031-04-17"),
        "health:export-recovered",
    )?];
    let mut fresh = export(&missing)?;
    ensure!(fresh.dated().is_empty());
    ensure_eq!(fresh.undated_source_ids().len(), 1);

    fresh.replace_from_signals(&recovered, date(AS_OF)?)?;
    ensure_eq!(fresh.dated().len(), 1);
    ensure_eq!(item(fresh.dated(), 0)?.days_remaining, 12);
    ensure_eq!(item(fresh.dated(), 0)?.bucket, DeadlineBucket::Within30Days);
    ensure_eq!(
        item(fresh.dated(), 0)?.resource,
        &signal_at(&recovered, 0)?.resource
    );
    ensure_eq!(item(fresh.dated(), 0)?.source, "health:export-recovered");
    ensure!(fresh.undated_source_ids().is_empty());
    Ok(())
}

#[test]
fn export_boundary_stays_transactional_when_a_later_assembly_fails() -> TestResult {
    let valid = [
        signal(
            "function-export-staged",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:export-staged",
        )?,
        signal(
            "function-export-staged",
            SignalState::Unknown,
            None,
            "health:export-staged-unknown",
        )?,
    ];
    let over_limit = (0..=MAX_DEADLINE_SIGNALS)
        .map(|_| {
            signal(
                "function-export-over-limit",
                SignalState::Pending,
                None,
                "health:export-limit",
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let adverse = [signal(
        "function-export-staged",
        SignalState::Pending,
        None,
        "health:export-adverse",
    )?];
    let recovered = [signal(
        "function-export-recovered",
        SignalState::Pending,
        Some("2031-04-18"),
        "health:export-recovered",
    )?];

    let mut calendar = export(&valid)?;
    ensure_eq!(calendar.dated().len(), 1);
    ensure_eq!(item(calendar.dated(), 0)?.source, "health:export-staged");
    ensure_eq!(calendar.undated_source_ids().len(), 1);
    ensure_eq!(
        *item(calendar.undated_source_ids(), 0)?,
        "health:export-staged-unknown"
    );
    let dated_before = calendar.dated().to_vec();
    let undated_before = calendar.undated_source_ids().to_vec();

    let failed = calendar.replace_from_signals(&over_limit, date(AS_OF)?);
    ensure_eq!(
        failed,
        Err(DeadlineError::InputLimitExceeded {
            actual: MAX_DEADLINE_SIGNALS + 1,
            limit: MAX_DEADLINE_SIGNALS,
        })
    );
    ensure_eq!(calendar.dated(), dated_before.as_slice());
    ensure_eq!(calendar.undated_source_ids(), undated_before.as_slice());

    calendar.replace_from_signals(&adverse, date(AS_OF)?)?;
    ensure!(calendar.dated().is_empty());
    ensure_eq!(calendar.undated_source_ids().len(), 1);
    ensure_eq!(
        *item(calendar.undated_source_ids(), 0)?,
        "health:export-adverse"
    );

    calendar.replace_from_signals(&recovered, date(AS_OF)?)?;
    ensure_eq!(calendar.dated().len(), 1);
    let entry = entry(calendar.dated(), 0)?;
    ensure_eq!(entry.date, date("2031-04-18")?);
    ensure_eq!(entry.days_remaining, 13);
    ensure_eq!(entry.bucket, DeadlineBucket::Within30Days);
    ensure_eq!(entry.resource, &signal_at(&recovered, 0)?.resource);
    ensure_eq!(entry.source, "health:export-recovered");
    ensure!(calendar.undated_source_ids().is_empty());
    Ok(())
}

#[test]
fn export_boundary_preserves_all_signal_classes_for_one_resource() -> TestResult {
    let signals = [
        signal(
            "function-export-mixed",
            SignalState::Pending,
            Some("2031-04-17"),
            "health:export-pending",
        )?,
        signal(
            "function-export-mixed",
            SignalState::Resolved,
            Some("2031-04-18"),
            "health:export-resolved",
        )?,
        signal(
            "function-export-mixed",
            SignalState::Unknown,
            None,
            "health:export-unknown",
        )?,
    ];
    let calendar = export(&signals)?;

    ensure_eq!(calendar.dated().len(), 1);
    ensure_eq!(item(calendar.dated(), 0)?.days_remaining, 12);
    ensure_eq!(
        item(calendar.dated(), 0)?.bucket,
        DeadlineBucket::Within30Days
    );
    ensure_eq!(item(calendar.dated(), 0)?.source, "health:export-pending");
    ensure_eq!(calendar.undated_source_ids().len(), 1);
    ensure_eq!(
        *item(calendar.undated_source_ids(), 0)?,
        "health:export-unknown"
    );
    Ok(())
}
