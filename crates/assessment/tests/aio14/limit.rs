use super::*;
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuild, MAX_RETIREMENT_KEY_BYTES, RejectedCause, UndatedRetirementSignal,
};

#[test]
fn calendar_builder_reports_the_exact_entry_limit_error() {
    assert_eq!(MAX_CALENDAR_ENTRIES, 4_096);
    let date = parse_date("2031-04-05").expect("valid calendar date");
    let lifecycle = std::iter::repeat_with(|| LifecycleSignal::Unknown {
        source_id: "source",
        kind: MilestoneKind::Block,
        date: Some(date),
        target: None,
    })
    .take(MAX_CALENDAR_ENTRIES + 1)
    .collect::<Vec<_>>();

    let at_limit = build_calendar_entries(&[], &lifecycle[..MAX_CALENDAR_ENTRIES], &[], &[])
        .expect("calendar accepts the maximum entry count");
    assert_eq!(at_limit.dated().len(), MAX_CALENDAR_ENTRIES);
    assert!(at_limit.undated().is_empty());
    assert!(at_limit.rejected().is_empty());
    assert_eq!(
        build_calendar_entries(&[], &lifecycle, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES,
        })
    );
}
#[test]
fn simultaneous_comparison_and_entry_overflow_preserves_buckets_and_recovers_distinctly() {
    assert_eq!(MAX_CALENDAR_ENTRIES, 4_096);
    assert_eq!(
        MAX_RETIREMENT_KEY_BYTES,
        MAX_CALENDAR_ENTRIES * MAX_SOURCE_ID_BYTES
    );
    let notice_id = "n".repeat(MAX_SOURCE_ID_BYTES - 2);
    let record = RetirementNoticeRecord {
        notice_id: &notice_id,
        service: "s",
        feature_version: "v",
        resource: None,
        effective: Some("2031-04-05"),
    };
    let large_notice_id = "l".repeat(MAX_SOURCE_ID_BYTES * 4 - 2);
    let large_record = RetirementNoticeRecord {
        notice_id: &large_notice_id,
        ..record
    };
    let notices = std::iter::repeat_with(|| {
        parse_retirement_notice(&record).expect("valid dated retirement notice")
    })
    .take(MAX_CALENDAR_ENTRIES - 6)
    .chain(std::iter::once(
        parse_retirement_notice(&large_record).expect("valid large-key retirement notice"),
    ))
    .chain(std::iter::once(
        parse_retirement_notice(&record).expect("valid excess retirement notice"),
    ))
    .collect::<Vec<_>>();
    assert_eq!(notices.len(), MAX_CALENDAR_ENTRIES - 4);
    assert_eq!(
        notices[0].notice_id().as_str().len()
            + notices[0].service().as_str().len()
            + notices[0].feature_version().as_str().len(),
        MAX_SOURCE_ID_BYTES
    );
    assert_eq!(
        notices[MAX_CALENDAR_ENTRIES - 6].notice_id().as_str().len()
            + notices[MAX_CALENDAR_ENTRIES - 6].service().as_str().len()
            + notices[MAX_CALENDAR_ENTRIES - 6]
                .feature_version()
                .as_str()
                .len(),
        MAX_SOURCE_ID_BYTES * 4
    );

    let undated_ids = [
        "u".repeat(MAX_SOURCE_ID_BYTES - 2),
        "v".repeat(MAX_SOURCE_ID_BYTES - 2),
    ];
    let undated_records = [
        RetirementNoticeRecord {
            notice_id: &undated_ids[0],
            effective: None,
            ..record
        },
        RetirementNoticeRecord {
            notice_id: &undated_ids[1],
            effective: None,
            ..record
        },
    ];
    let undated_signals = [
        UndatedRetirementSignal::parse(&undated_records[0])
            .expect("valid undated retirement")
            .expect("missing effective date remains undated"),
        UndatedRetirementSignal::parse(&undated_records[1])
            .expect("valid undated retirement")
            .expect("missing effective date remains undated"),
    ];
    let initial_date = parse_date("2031-04-05").expect("valid initial date");
    let initial = [
        LifecycleSignal::Unknown {
            source_id: "initial:dated",
            kind: MilestoneKind::Block,
            date: Some(initial_date),
            target: Some("runtime:dated"),
        },
        LifecycleSignal::Unknown {
            source_id: "initial:undated",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some("runtime:undated"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: None,
            target: Some("runtime:rejected"),
        },
        LifecycleSignal::UndatedRetirement(&undated_signals[0]),
        LifecycleSignal::UndatedRetirement(&undated_signals[1]),
    ];
    let initial_notice_count = MAX_CALENDAR_ENTRIES - 5;
    let initial_retirement_key_bytes = undated_records
        .iter()
        .map(|entry| {
            entry.notice_id.len()
                + entry.service.len()
                + entry.feature_version.len()
                + entry.resource.map_or(0, str::len)
        })
        .sum::<usize>()
        + notices[..initial_notice_count]
            .iter()
            .map(|notice| {
                notice.notice_id().as_str().len()
                    + notice.service().as_str().len()
                    + notice.feature_version().as_str().len()
                    + notice.resource().map_or(0, |value| value.as_str().len())
            })
            .sum::<usize>();
    assert_eq!(initial_retirement_key_bytes, MAX_RETIREMENT_KEY_BYTES);

    let accepted = build_calendar_entries(&[], &initial, &[], &notices[..initial_notice_count])
        .expect("mixed calendar accepts both exact limits");
    assert_mixed_limit_buckets(&accepted);
    assert!(
        accepted
            .undated()
            .iter()
            .any(|entry| entry.source_id == undated_ids[0])
    );
    assert!(
        accepted
            .undated()
            .iter()
            .any(|entry| entry.source_id == undated_ids[1])
    );

    let prior_date = parse_date("2031-04-04").expect("valid prior date");
    let prior = [
        LifecycleSignal::Unknown {
            source_id: "prior:dated",
            kind: MilestoneKind::Deprecation,
            date: Some(prior_date),
            target: Some("runtime:prior-dated"),
        },
        LifecycleSignal::Unknown {
            source_id: "prior:undated",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime:prior-undated"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime:prior-rejected"),
        },
    ];
    let mut current = CalendarBuild::default();
    current
        .replace(&[], &prior, &[], &[])
        .expect("distinct prior calendar fills all three buckets");
    assert_distinct_prior_buckets(&current);
    let previous = current.clone();

    assert_eq!(
        current.replace(&[], &initial, &[], &notices),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES,
        })
    );
    assert_eq!(current.dated(), previous.dated());
    assert_eq!(current.undated(), previous.undated());
    assert_eq!(current.rejected(), previous.rejected());

    let recovery_date = parse_date("2031-04-06").expect("valid recovery date");
    let recovery = [LifecycleSignal::Unknown {
        source_id: "recovered:distinct",
        kind: MilestoneKind::Deprecation,
        date: Some(recovery_date),
        target: Some("runtime:recovered"),
    }];
    current
        .replace(&[], &recovery, &[], &[])
        .expect("distinct calendar recovers after refusal");
    assert_recovered_calendar(&current);
}

fn assert_distinct_prior_buckets(calendar: &CalendarBuild<'_>) {
    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(calendar.dated()[0].source_id, "prior:dated");
    assert_eq!(
        calendar.dated()[0].date,
        parse_date("2031-04-04").expect("valid prior date")
    );
    assert_eq!(calendar.undated().len(), 1);
    assert_eq!(calendar.undated()[0].source_id, "prior:undated");
    assert_eq!(calendar.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(calendar.rejected().len(), 1);
    assert_eq!(calendar.rejected()[0].source_id, "");
    assert_eq!(calendar.rejected()[0].cause, RejectedCause::MissingSourceId);
}

fn assert_initial_buckets(calendar: &CalendarBuild<'_>) {
    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(calendar.dated()[0].source_id, "initial:dated");
    assert_eq!(
        calendar.dated()[0].date,
        parse_date("2031-04-05").expect("valid initial date")
    );
    assert_eq!(calendar.undated().len(), 1);
    assert_eq!(calendar.undated()[0].source_id, "initial:undated");
    assert_eq!(calendar.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(calendar.rejected().len(), 1);
    assert_eq!(calendar.rejected()[0].source_id, "");
    assert_eq!(calendar.rejected()[0].cause, RejectedCause::MissingSourceId);
}

fn assert_mixed_limit_buckets(calendar: &CalendarBuild<'_>) {
    assert_eq!(calendar.dated().len(), MAX_CALENDAR_ENTRIES - 4);
    assert!(
        calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "initial:dated")
    );
    assert_eq!(
        calendar
            .dated()
            .iter()
            .filter(|entry| entry.kind == CalendarSignalKind::Retirement)
            .count(),
        MAX_CALENDAR_ENTRIES - 5
    );
    assert_eq!(calendar.undated().len(), 3);
    assert!(
        calendar
            .undated()
            .iter()
            .any(|entry| entry.source_id == "initial:undated")
    );
    assert!(
        calendar
            .undated()
            .iter()
            .all(|entry| entry.cause == UndatedCause::UnknownDate)
    );
    assert_eq!(
        calendar
            .undated()
            .iter()
            .filter(|entry| entry.kind == CalendarSignalKind::Retirement)
            .count(),
        2
    );
    assert_eq!(calendar.rejected().len(), 1);
    assert_eq!(calendar.rejected()[0].source_id, "");
    assert_eq!(calendar.rejected()[0].cause, RejectedCause::MissingSourceId);
    assert_eq!(
        calendar.dated().len() + calendar.undated().len() + calendar.rejected().len(),
        MAX_CALENDAR_ENTRIES
    );
}

fn assert_recovered_calendar(calendar: &CalendarBuild<'_>) {
    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(calendar.dated()[0].source_id, "recovered:distinct");
    assert_eq!(
        calendar.dated()[0].date,
        parse_date("2031-04-06").expect("valid recovery date")
    );
    assert_eq!(
        calendar.dated()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        calendar.dated()[0].target,
        CalendarTarget::UnknownLifecycle(Some("runtime:recovered"))
    );
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
}

#[test]
fn entry_limit_refusal_preserves_all_buckets_and_recovers_distinctly() {
    let initial_date = parse_date("2031-04-05").expect("valid initial date");
    let initial = [
        LifecycleSignal::Unknown {
            source_id: "initial:dated",
            kind: MilestoneKind::Block,
            date: Some(initial_date),
            target: Some("runtime:dated"),
        },
        LifecycleSignal::Unknown {
            source_id: "initial:undated",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some("runtime:undated"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: None,
            target: Some("runtime:rejected"),
        },
    ];
    let mut current = CalendarBuild::default();
    current
        .replace(&[], &initial, &[], &[])
        .expect("initial calendar fills all three buckets");
    assert_initial_buckets(&current);
    let previous = current.clone();

    let over_limit = std::iter::repeat_with(|| LifecycleSignal::Unknown {
        source_id: "replacement:dated",
        kind: MilestoneKind::Block,
        date: Some(initial_date),
        target: Some("runtime:replacement"),
    })
    .take(MAX_CALENDAR_ENTRIES + 1)
    .collect::<Vec<_>>();
    let at_limit = build_calendar_entries(&[], &over_limit[..MAX_CALENDAR_ENTRIES], &[], &[])
        .expect("replacement prefix is accepted at the exact entry limit");
    assert_eq!(at_limit.dated().len(), MAX_CALENDAR_ENTRIES);
    assert!(
        at_limit
            .dated()
            .iter()
            .all(|entry| entry.source_id == "replacement:dated")
    );
    assert!(at_limit.undated().is_empty());
    assert!(at_limit.rejected().is_empty());

    assert_eq!(
        current.replace(&[], &over_limit, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES,
        })
    );
    assert_eq!(current.dated(), previous.dated());
    assert_eq!(current.undated(), previous.undated());
    assert_eq!(current.rejected(), previous.rejected());

    let recovery_date = parse_date("2031-04-06").expect("valid recovery date");
    let recovery = [LifecycleSignal::Unknown {
        source_id: "recovered:distinct",
        kind: MilestoneKind::Deprecation,
        date: Some(recovery_date),
        target: Some("runtime:recovered"),
    }];
    current
        .replace(&[], &recovery, &[], &[])
        .expect("distinct calendar recovers after refusal");
    assert_recovered_calendar(&current);
}
