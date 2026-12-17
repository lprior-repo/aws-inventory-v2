use inventory_assessment::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
use inventory_assessment::ops::calendar_order::{
    CalendarOrderError, MAX_ORDERED_ENTRIES, build_ordered_calendar_entries, order_calendar_entries,
};
use inventory_assessment::ops::certificate_expiry::{
    CertificateExpiry, CertificateExpirySource, CertificateExpiryValue,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use inventory_assessment::ops::health_change::{HealthEventStatus, ScheduledChange};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuild, CalendarEntry, CalendarSignalKind, CalendarTarget, EksLifecycleSignal,
    LifecycleSignal, RejectedCause, UndatedCause, build_calendar_entries,
};
use inventory_assessment::ops::service_retirement::{
    RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{EpochMillis, Region};
use proptest::prelude::*;
use std::error::Error;

fn event(source_id: &str, millis: i64) -> Result<ScheduledChange, Box<dyn Error>> {
    Ok(ScheduledChange::new(
        format!("arn:test:health:{source_id}"),
        source_id.to_owned(),
        HealthEventStatus::Scheduled,
        None,
        Region::parse("us-east-1")?,
        EpochMillis::new(millis)?,
        Some(EpochMillis::new(millis + 3_600_000)?),
    )?)
}

#[test]
fn ordered_builder_preserves_equal_keys_and_interleaves_expiries() -> Result<(), Box<dyn Error>> {
    let start = 1_933_156_800_000;
    let long = ScheduledChange::new(
        "arn:test:health:same".to_owned(),
        "same".to_owned(),
        HealthEventStatus::Scheduled,
        None,
        Region::parse("us-east-1")?,
        EpochMillis::new(start)?,
        Some(EpochMillis::new(start + 7_200_000)?),
    )?;
    let changes = [long, event("same", start)?, event("later", start + 2)?];
    let expiry = |id: &str, value| -> Result<CertificateExpiry, Box<dyn Error>> {
        Ok(CertificateExpiry::new(
            "cert".to_owned(),
            value,
            CertificateExpirySource::new(id.to_owned())?,
        )?)
    };
    let instant = EpochMillis::new(start + 1)?;
    let known = [expiry("acm", CertificateExpiryValue::Known(instant))?];
    let calendar = build_ordered_calendar_entries(&changes, &[], &known, &[])?;
    let date = parse_date("2031-04-05")?;
    assert_eq!(
        calendar
            .dated
            .iter()
            .map(|item| (
                item.source_id,
                item.date,
                item.instant.map(EpochMillis::value),
                item.end_instant.map(EpochMillis::value),
            ))
            .collect::<Vec<_>>(),
        [
            ("same", date, Some(start), Some(start + 7_200_000)),
            ("same", date, Some(start), Some(start + 3_600_000)),
            ("acm", date, Some(start + 1), None),
            ("later", date, Some(start + 2), Some(start + 3_600_002)),
        ]
    );
    assert_eq!(calendar.dated[2].instant, Some(instant));
    assert_eq!(
        calendar.dated[2].target,
        CalendarTarget::Certificate("cert")
    );
    let adverse = [
        expiry("unknown", CertificateExpiryValue::Unknown)?,
        expiry(
            "unrepresentable",
            CertificateExpiryValue::Known(EpochMillis::new(i64::MAX)?),
        )?,
    ];
    let next = build_ordered_calendar_entries(&[], &[], &adverse, &[])?;
    assert!(next.dated.is_empty());
    assert_eq!(next.undated.len(), 2);
    assert_eq!(next.undated[0].source_id, "unknown");
    assert_eq!(next.undated[0].cause, UndatedCause::UnknownExpiry);
    assert_eq!(next.undated[1].source_id, "unrepresentable");
    assert_eq!(next.undated[1].cause, UndatedCause::UnrepresentableInstant);
    assert!(next.rejected.is_empty());
    Ok(())
}

#[test]
fn dated_entries_are_chronological_and_repeat_deterministically() -> Result<(), Box<dyn Error>> {
    let lifecycle = [
        LifecycleSignal::Unknown {
            source_id: "a-later-date",
            kind: MilestoneKind::Block,
            date: Some(parse_date("2032-01-15")?),
            target: Some("rds:postgres"),
        },
        LifecycleSignal::Unknown {
            source_id: "z-earlier-date",
            kind: MilestoneKind::StandardSupportEnd,
            date: Some(parse_date("2031-12-20")?),
            target: Some("lambda:python3.13"),
        },
        LifecycleSignal::Unknown {
            source_id: "m-middle-date",
            kind: MilestoneKind::Deprecation,
            date: Some(parse_date("2030-06-01")?),
            target: Some("service:example"),
        },
    ];

    let first = build_ordered_calendar_entries(&[], &lifecycle, &[], &[])?;
    let repeated = build_ordered_calendar_entries(&[], &lifecycle, &[], &[])?;

    assert_eq!(
        first
            .dated
            .iter()
            .map(|entry| (entry.source_id, entry.date))
            .collect::<Vec<_>>(),
        [
            ("m-middle-date", parse_date("2030-06-01")?),
            ("z-earlier-date", parse_date("2031-12-20")?),
            ("a-later-date", parse_date("2032-01-15")?),
        ]
    );
    assert_eq!(first, repeated);
    assert!(first.undated.is_empty());
    Ok(())
}

#[test]
fn mixed_timed_and_date_only_entries_follow_utc_order() -> Result<(), Box<dyn Error>> {
    const FIRST_MILLIS: i64 = 1_933_156_800_000;
    const MILLIS_PER_DAY: i64 = 86_400_000;

    let events = [
        event("a-later-in-day", FIRST_MILLIS + 1_000)?,
        event("z-earlier-in-day", FIRST_MILLIS + 500)?,
        event("y-next-utc-day", FIRST_MILLIS + MILLIS_PER_DAY)?,
    ];
    let lifecycle = [LifecycleSignal::Unknown {
        source_id: "m-date-only",
        kind: MilestoneKind::Block,
        date: Some(parse_date("2031-04-05")?),
        target: None,
    }];

    let calendar = build_ordered_calendar_entries(&events, &lifecycle, &[], &[])?;
    let actual = calendar
        .dated
        .iter()
        .map(|entry| (entry.source_id, entry.date, entry.instant))
        .collect::<Vec<_>>();

    assert_eq!(actual.len(), 4);
    assert_eq!(actual[0].0, "m-date-only");
    assert_eq!(actual[0].1, parse_date("2031-04-05")?);
    assert_eq!(actual[0].2, None);
    assert_eq!(actual[1].0, "z-earlier-in-day");
    assert_eq!(actual[1].1, parse_date("2031-04-05")?);
    assert_eq!(actual[1].2, Some(EpochMillis::new(FIRST_MILLIS + 500)?));
    assert_eq!(actual[2].0, "a-later-in-day");
    assert_eq!(actual[2].1, parse_date("2031-04-05")?);
    assert_eq!(actual[2].2, Some(EpochMillis::new(FIRST_MILLIS + 1_000)?));
    assert_eq!(actual[3].0, "y-next-utc-day");
    assert_eq!(actual[3].1, parse_date("2031-04-06")?);
    assert_eq!(
        actual[3].2,
        Some(EpochMillis::new(FIRST_MILLIS + MILLIS_PER_DAY)?)
    );
    assert!(calendar.undated.is_empty());
    Ok(())
}

#[test]
fn ordering_handles_full_public_epoch_millisecond_range() -> Result<(), Box<dyn Error>> {
    let date = parse_date("1970-01-01")?;
    let values = [i64::MAX, 0, 1, i64::MAX - 1];
    let entries = values
        .into_iter()
        .map(|millis| -> Result<_, Box<dyn Error>> {
            Ok(CalendarEntry {
                date,
                instant: Some(EpochMillis::new(millis)?),
                end_instant: None,
                kind: CalendarSignalKind::CertificateExpiry,
                source_id: match millis {
                    0 => "minimum",
                    1 => "minimum-adjacent",
                    value if value == i64::MAX - 1 => "maximum-adjacent",
                    i64::MAX => "maximum",
                    _ => "unexpected",
                },
                target: CalendarTarget::Certificate("certificate"),
            })
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_boxed_slice();
    let mut calendar = CalendarBuild {
        dated: entries,
        ..CalendarBuild::default()
    };

    order_calendar_entries(&mut calendar)?;

    assert_eq!(
        calendar
            .dated
            .iter()
            .map(|entry| (entry.source_id, entry.instant.map(EpochMillis::value)))
            .collect::<Vec<_>>(),
        [
            ("minimum", Some(0)),
            ("minimum-adjacent", Some(1)),
            ("maximum-adjacent", Some(i64::MAX - 1)),
            ("maximum", Some(i64::MAX)),
        ]
    );
    Ok(())
}

#[test]
fn utc_instant_precedes_inconsistent_stored_date_for_ordering() -> Result<(), Box<dyn Error>> {
    const FIRST_INSTANT: i64 = 0;
    let first_instant = EpochMillis::new(FIRST_INSTANT)?;
    let mut calendar = CalendarBuild {
        dated: vec![
            CalendarEntry {
                date: parse_date("1970-01-01")?,
                instant: Some(first_instant),
                end_instant: None,
                kind: CalendarSignalKind::CertificateExpiry,
                source_id: "z-later-identity",
                target: CalendarTarget::Certificate("z"),
            },
            CalendarEntry {
                date: parse_date("1970-01-02")?,
                instant: Some(first_instant),
                end_instant: None,
                kind: CalendarSignalKind::CertificateExpiry,
                source_id: "a-earlier-identity",
                target: CalendarTarget::Certificate("a"),
            },
        ]
        .into_boxed_slice(),
        ..Default::default()
    };

    order_calendar_entries(&mut calendar)?;

    assert_eq!(calendar.dated[0].source_id, "a-earlier-identity");
    assert_eq!(calendar.dated[1].source_id, "z-later-identity");
    assert_eq!(calendar.dated[0].date, parse_date("1970-01-02")?);
    assert_eq!(calendar.dated[1].date, parse_date("1970-01-01")?);
    assert_eq!(calendar.dated[0].instant, Some(first_instant));
    assert_eq!(calendar.dated[1].instant, Some(first_instant));
    Ok(())
}

#[test]
fn public_calendar_builder_orders_instants_and_recovers_after_unusable_dates()
-> Result<(), Box<dyn Error>> {
    const FIRST_INSTANT: i64 = 1_933_156_800_000;
    let valid_date = parse_date("2031-04-05")?;
    let events = [
        event("a-later-in-day", FIRST_INSTANT + 1_000)?,
        event("z-earlier-in-day", FIRST_INSTANT + 500)?,
        event("b-equal-instant", FIRST_INSTANT + 500)?,
        event("a-equal-instant", FIRST_INSTANT + 500)?,
    ];
    let invalid_date = parse_date("2031-02-30");
    assert_eq!(invalid_date, Err(LifecycleInputError::InvalidDate));
    let lifecycle = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:date-only",
            kind: MilestoneKind::Block,
            date: Some(valid_date),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:missing-date",
            kind: MilestoneKind::StandardSupportEnd,
            date: None,
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:invalid-date",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: invalid_date.ok(),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Deprecation,
            date: Some(valid_date),
            target: None,
        },
    ];

    let successful = build_calendar_entries(&events, &lifecycle, &[], &[])?;
    assert_eq!(
        successful
            .dated
            .iter()
            .map(|entry| (entry.source_id, entry.instant))
            .collect::<Vec<_>>(),
        [
            ("lifecycle:date-only", None),
            (
                "a-equal-instant",
                Some(EpochMillis::new(FIRST_INSTANT + 500)?),
            ),
            (
                "b-equal-instant",
                Some(EpochMillis::new(FIRST_INSTANT + 500)?),
            ),
            (
                "z-earlier-in-day",
                Some(EpochMillis::new(FIRST_INSTANT + 500)?),
            ),
            (
                "a-later-in-day",
                Some(EpochMillis::new(FIRST_INSTANT + 1_000)?),
            ),
        ]
    );
    assert_eq!(successful.dated[0].date, valid_date);
    assert_eq!(successful.undated.len(), 2);
    assert_eq!(successful.undated[0].source_id, "lifecycle:invalid-date");
    assert_eq!(successful.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(successful.undated[1].source_id, "lifecycle:missing-date");
    assert_eq!(successful.undated[1].cause, UndatedCause::UnknownDate);
    assert_eq!(successful.rejected.len(), 1);
    assert_eq!(successful.rejected[0].source_id, "");
    assert_eq!(successful.rejected[0].cause, RejectedCause::MissingSourceId);

    let adverse = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:missing-date",
            kind: MilestoneKind::StandardSupportEnd,
            date: None,
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:invalid-date",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: invalid_date.ok(),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Deprecation,
            date: Some(valid_date),
            target: None,
        },
    ];
    let rejected = build_calendar_entries(&[], &adverse, &[], &[])?;
    let repeated_rejected = build_calendar_entries(&[], &adverse, &[], &[])?;
    assert!(rejected.dated.is_empty());
    assert_eq!(rejected.undated.len(), 2);
    assert_eq!(rejected.undated[0].source_id, "lifecycle:invalid-date");
    assert_eq!(rejected.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(rejected.undated[1].source_id, "lifecycle:missing-date");
    assert_eq!(rejected.undated[1].cause, UndatedCause::UnknownDate);
    assert_eq!(rejected.rejected.len(), 1);
    assert_eq!(rejected.rejected[0].cause, RejectedCause::MissingSourceId);
    assert_eq!(rejected, repeated_rejected);
    assert_eq!(build_calendar_entries(&events, &lifecycle, &[], &[])?, successful);
    Ok(())
}

#[test]
fn equal_utc_instants_use_stable_source_identity_order() -> Result<(), Box<dyn Error>> {
    const INSTANT: i64 = 1_933_156_800_000;
    let events = [
        event("health:source-b", INSTANT)?,
        event("health:source-a", INSTANT)?,
    ];
    let mut result = build_calendar_entries(&events, &[], &[], &[])?;
    result.dated.reverse();
    order_calendar_entries(&mut result)?;

    assert_eq!(result.dated.len(), 2);
    assert_eq!(result.dated[0].source_id, "health:source-a");
    assert_eq!(result.dated[1].source_id, "health:source-b");
    assert_eq!(result.dated[0].instant, Some(EpochMillis::new(INSTANT)?));
    assert_eq!(result.dated[1].instant, result.dated[0].instant);
    assert_eq!(result.dated[0].date, parse_date("2031-04-05")?);
    assert_eq!(result.dated[1].date, result.dated[0].date);
    assert!(result.undated.is_empty());
    Ok(())
}

#[test]
fn malformed_date_is_rejected_and_absent_dates_after_success_stay_undated()
-> Result<(), Box<dyn Error>> {
    let valid_date = parse_date("2031-04-05")?;
    let valid = [LifecycleSignal::Unknown {
        source_id: "lifecycle:valid",
        kind: MilestoneKind::Block,
        date: Some(valid_date),
        target: None,
    }];
    let accepted = build_ordered_calendar_entries(&[], &valid, &[], &[])?;
    let repeated = build_ordered_calendar_entries(&[], &valid, &[], &[])?;
    assert_eq!(accepted.dated.len(), 1);
    assert_eq!(accepted.dated[0].source_id, "lifecycle:valid");
    assert_eq!(accepted.dated[0].date, valid_date);
    assert!(accepted.undated.is_empty());
    assert!(accepted.rejected.is_empty());
    assert_eq!(accepted, repeated);

    let malformed_date = parse_date("2031-02-30");
    assert_eq!(malformed_date, Err(LifecycleInputError::InvalidDate));
    let malformed_date = malformed_date.ok();
    let mixed = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:valid",
            kind: MilestoneKind::Block,
            date: Some(valid_date),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:invalid-date",
            kind: MilestoneKind::StandardSupportEnd,
            date: malformed_date,
            target: Some("rds:postgres"),
        },
        LifecycleSignal::Unknown {
            source_id: "lifecycle:absent-date",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: None,
            target: Some("rds:postgres"),
        },
    ];
    let mixed_result = build_ordered_calendar_entries(&[], &mixed, &[], &[])?;
    assert_eq!(mixed_result.dated.len(), 1);
    assert_eq!(mixed_result.dated[0].source_id, "lifecycle:valid");
    assert_eq!(mixed_result.dated[0].date, valid_date);
    assert_eq!(mixed_result.undated.len(), 2);
    assert_eq!(mixed_result.undated[0].source_id, "lifecycle:absent-date");
    assert_eq!(mixed_result.undated[0].cause, UndatedCause::UnknownDate);
    assert_eq!(mixed_result.undated[1].source_id, "lifecycle:invalid-date");
    assert_eq!(mixed_result.undated[1].cause, UndatedCause::UnknownDate);
    assert!(mixed_result.rejected.is_empty());

    let absent = [LifecycleSignal::Unknown {
        source_id: "lifecycle:absent-date",
        kind: MilestoneKind::StandardSupportEnd,
        date: None,
        target: Some("rds:postgres"),
    }];
    let rejected = build_ordered_calendar_entries(&[], &absent, &[], &[])?;

    assert!(rejected.dated.is_empty());
    assert_eq!(rejected.undated.len(), 1);
    assert_eq!(rejected.undated[0].source_id, "lifecycle:absent-date");
    assert_eq!(
        rejected.undated[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(rejected, build_calendar_entries(&[], &absent, &[], &[])?);
    assert!(rejected.rejected.is_empty());
    Ok(())
}

#[test]
fn entry_limit_is_inclusive_and_oversized_public_input_is_rejected() -> Result<(), Box<dyn Error>> {
    const INSTANT: i64 = 1_933_156_800_000;
    let oversized: Vec<_> = (0..=MAX_ORDERED_ENTRIES)
        .rev()
        .map(|index| event(&format!("health:{index:04}"), INSTANT))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        build_calendar_entries(&oversized, &[], &[], &[]),
        Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        })
    );

    let exact = build_calendar_entries(&oversized[1..], &[], &[], &[])?;
    let expected_date = parse_date("2031-04-05")?;
    let expected_instant = Some(EpochMillis::new(INSTANT)?);
    assert_eq!(exact.dated.len(), MAX_ORDERED_ENTRIES);
    assert_eq!(exact.dated.first().map(|entry| entry.source_id), Some("health:0000"));
    assert_eq!(exact.dated.last().map(|entry| entry.source_id), Some("health:4095"));
    assert!(exact
        .dated
        .windows(2)
        .all(|pair| pair[0].source_id < pair[1].source_id));
    assert!(exact
        .dated
        .iter()
        .all(|entry| entry.date == expected_date && entry.instant == expected_instant));
    assert!(exact.undated.is_empty());
    assert!(exact.rejected.is_empty());

    let undated_lifecycle = [LifecycleSignal::Unknown {
        source_id: "lifecycle:undated-limit-boundary",
        kind: MilestoneKind::StandardSupportEnd,
        date: None,
        target: None,
    }];
    assert_eq!(
        build_calendar_entries(&oversized[1..], &undated_lifecycle, &[], &[]),
        Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        })
    );
    let exact_with_undated =
        build_calendar_entries(&oversized[2..], &undated_lifecycle, &[], &[])?;
    assert_eq!(exact_with_undated.dated.len(), MAX_ORDERED_ENTRIES - 1);
    assert_eq!(exact_with_undated.undated.len(), 1);
    assert_eq!(
        exact_with_undated.undated[0].source_id,
        "lifecycle:undated-limit-boundary"
    );
    assert_eq!(
        exact_with_undated.undated[0].cause,
        UndatedCause::UnknownDate
    );
    assert!(exact_with_undated.rejected.is_empty());

    let across_categories_lifecycle = [LifecycleSignal::Unknown {
        source_id: "lifecycle:dated-limit-boundary",
        kind: MilestoneKind::Block,
        date: Some(expected_date),
        target: None,
    }];
    let expiry_instant = EpochMillis::new(INSTANT)?;
    let expiries = [CertificateExpiry::new(
        "certificate".to_owned(),
        CertificateExpiryValue::Known(expiry_instant),
        CertificateExpirySource::new("certificate-source".to_owned())?,
    )?];
    let retirements = [parse_retirement_notice(&RetirementNoticeRecord {
        notice_id: "retirement:limit-boundary",
        service: "test-service",
        feature_version: "test-v1",
        resource: None,
        effective: Some("2031-04-06"),
    })?];
    let across_categories = build_calendar_entries(
        &oversized[4..],
        &across_categories_lifecycle,
        &expiries,
        &retirements,
    )?;
    assert_eq!(across_categories.dated.len(), MAX_ORDERED_ENTRIES);
    assert_eq!(
        across_categories
            .dated
            .iter()
            .filter(|entry| entry.date == expected_date)
            .count(),
        MAX_ORDERED_ENTRIES - 1
    );
    assert_eq!(
        across_categories.dated.last().map(|entry| entry.source_id),
        Some("retirement:limit-boundary")
    );
    assert!(across_categories.dated.iter().any(|entry| {
        entry.source_id == "lifecycle:dated-limit-boundary"
            && matches!(
                &entry.kind,
                CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
            )
    }));
    assert!(across_categories.dated.iter().any(|entry| {
        entry.source_id == "certificate-source"
            && matches!(&entry.kind, CalendarSignalKind::CertificateExpiry)
    }));
    assert!(across_categories.dated.iter().any(|entry| {
        entry.source_id == "retirement:limit-boundary"
            && matches!(&entry.kind, CalendarSignalKind::Retirement)
    }));
    assert!(across_categories.undated.is_empty());
    assert!(across_categories.rejected.is_empty());
    Ok(())
}

#[test]
fn direct_ordering_rejects_oversized_calendar_without_mutation() -> Result<(), Box<dyn Error>> {
    let date = parse_date("2031-04-05")?;
    let instant = EpochMillis::new(1_933_156_800_000)?;
    let source_ids: Vec<_> = (0..=MAX_ORDERED_ENTRIES)
        .map(|index| format!("health:{index:04}"))
        .collect();
    let dated = source_ids
        .iter()
        .rev()
        .map(|source_id| CalendarEntry {
            date,
            instant: Some(instant),
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id,
            target: CalendarTarget::Certificate("certificate"),
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let mut calendar = CalendarBuild {
        dated,
        ..CalendarBuild::default()
    };

    assert_eq!(
        order_calendar_entries(&mut calendar),
        Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        })
    );
    assert_eq!(calendar.dated.len(), MAX_ORDERED_ENTRIES + 1);
    assert!(calendar
        .dated
        .iter()
        .zip(source_ids.iter().rev())
        .all(|(entry, source_id)| entry.source_id == source_id.as_str()));
    assert_eq!(calendar.dated.first().map(|entry| entry.source_id), Some("health:4096"));
    assert_eq!(calendar.dated.last().map(|entry| entry.source_id), Some("health:0000"));
    Ok(())
}

#[test]
fn eks_expansion_observes_the_ordered_entry_limit() -> Result<(), Box<dyn Error>> {
    let dual_date_milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.30",
        standard_support_end: "2031-04-05",
        extended_support_end: Some("2031-10-05"),
    })?;
    let dual_date_ids: Vec<_> = (0..MAX_ORDERED_ENTRIES / 2 + 1)
        .map(|index| format!("eks:{index:04}"))
        .collect();
    let dual_date_signals: Vec<_> = dual_date_ids
        .iter()
        .map(|source_id| EksLifecycleSignal::new(&dual_date_milestone, source_id))
        .collect::<Result<_, _>>()?;
    let dual_date_lifecycle: Vec<_> = dual_date_signals
        .iter()
        .map(LifecycleSignal::Eks)
        .collect();

    assert_eq!(
        build_calendar_entries(
            &[],
            &dual_date_lifecycle,
            &[],
            &[],
        ),
        Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        })
    );
    let exact_dual_date = build_calendar_entries(
        &[],
        &dual_date_lifecycle[..MAX_ORDERED_ENTRIES / 2],
        &[],
        &[],
    )?;
    let standard_end = parse_date("2031-04-05")?;
    let extended_end = parse_date("2031-10-05")?;
    assert_eq!(exact_dual_date.dated.len(), MAX_ORDERED_ENTRIES);
    assert!(exact_dual_date.dated[..MAX_ORDERED_ENTRIES / 2]
        .iter()
        .all(|entry| entry.date == standard_end
            && matches!(
                &entry.kind,
                CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
            )));
    assert!(exact_dual_date.dated[MAX_ORDERED_ENTRIES / 2..]
        .iter()
        .all(|entry| entry.date == extended_end
            && matches!(
                &entry.kind,
                CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
            )));
    assert_eq!(exact_dual_date.dated[0].source_id, "eks:0000");
    assert_eq!(
        exact_dual_date.dated[MAX_ORDERED_ENTRIES / 2 - 1].source_id,
        "eks:2047"
    );
    assert_eq!(exact_dual_date.dated[MAX_ORDERED_ENTRIES / 2].source_id, "eks:0000");
    assert!(exact_dual_date.undated.is_empty());
    assert!(exact_dual_date.rejected.is_empty());

    let single_date_milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.31",
        standard_support_end: "2031-04-05",
        extended_support_end: None,
    })?;
    let single_date_ids: Vec<_> = (0..MAX_ORDERED_ENTRIES / 2)
        .map(|index| format!("eks-single:{index:04}"))
        .collect();
    let single_date_signals: Vec<_> = single_date_ids
        .iter()
        .map(|source_id| EksLifecycleSignal::new(&single_date_milestone, source_id))
        .collect::<Result<_, _>>()?;
    let single_date_lifecycle: Vec<_> = single_date_signals
        .iter()
        .map(LifecycleSignal::Eks)
        .collect();
    let exact_single_date =
        build_calendar_entries(&[], &single_date_lifecycle, &[], &[])?;
    assert_eq!(exact_single_date.dated.len(), MAX_ORDERED_ENTRIES / 2);
    assert!(exact_single_date.dated.iter().all(|entry| {
        entry.date == standard_end
            && matches!(
                &entry.kind,
                CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
            )
    }));
    assert_eq!(
        exact_single_date.dated.first().map(|entry| entry.source_id),
        Some("eks-single:0000")
    );
    assert_eq!(
        exact_single_date.dated.last().map(|entry| entry.source_id),
        Some("eks-single:2047")
    );
    assert_eq!(exact_single_date.undated.len(), MAX_ORDERED_ENTRIES / 2);
    assert_eq!(
        exact_single_date
            .undated
            .first()
            .map(|entry| entry.source_id),
        Some("eks-single:0000")
    );
    assert_eq!(
        exact_single_date
            .undated
            .last()
            .map(|entry| entry.source_id),
        Some("eks-single:2047")
    );
    assert!(exact_single_date.undated.iter().all(|entry| {
        matches!(&entry.cause, UndatedCause::UnknownDate)
            && matches!(
                &entry.kind,
                CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
            )
    }));
    assert!(exact_single_date.rejected.is_empty());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(15015),
        ..ProptestConfig::default()
    })]

    #[test]
    fn consuming_boundary_orders_mixed_dates_and_preserves_undated_evidence(
        rows in prop::collection::vec(("[a-z]{1,12}", any::<bool>()), 0..32)
    ) {
        let early = parse_date("2031-04-05")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let late = parse_date("2031-04-06")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let mut lifecycle: Vec<_> = rows
            .iter()
            .map(|(source_id, is_late)| LifecycleSignal::Unknown {
                source_id,
                kind: MilestoneKind::Block,
                date: Some(if *is_late { late } else { early }),
                target: None,
            })
            .collect();
        lifecycle.push(LifecycleSignal::Unknown {
            source_id: "lifecycle:undated",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: None,
            target: None,
        });

        let first = build_ordered_calendar_entries(&[], &lifecycle, &[], &[])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let repeated = build_ordered_calendar_entries(&[], &lifecycle, &[], &[])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let output: Vec<_> = first
            .dated
            .iter()
            .map(|entry| (entry.date, entry.source_id))
            .collect();
        let mut expected: Vec<_> = rows
            .iter()
            .map(|(source_id, is_late)| (if *is_late { late } else { early }, source_id.as_str()))
            .collect();
        expected.sort();

        prop_assert_eq!(output, expected);
        prop_assert_eq!(&first, &repeated);
        prop_assert_eq!(first.dated.len(), rows.len());
        prop_assert_eq!(first.undated.len(), 1);
        prop_assert_eq!(first.undated[0].source_id, "lifecycle:undated");
        prop_assert_eq!(&first.undated[0].cause, &UndatedCause::UnknownDate);
    }
}
