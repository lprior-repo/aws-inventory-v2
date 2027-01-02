use super::*;
use inventory_assessment::ops::maintenance_calendar::{CalendarBuildError, MAX_CALENDAR_ENTRIES};
use inventory_assessment::ops::service_retirement::RetirementInputError;

#[test]
fn scheduled_change_utc_rollover_and_instant_bounds_are_preserved() {
    let rollover = [
        event("health:after-midnight", 86_400_000),
        event("health:before-midnight", 86_399_999),
    ];
    let result = calendar(&rollover, &[], &[], &[]);
    let [before, after] = result.dated() else {
        panic!("expected two events across midnight");
    };
    assert_eq!(
        before.date,
        parse_date("1970-01-01").expect("valid boundary date")
    );
    assert_eq!(before.source_id, "health:before-midnight");
    assert_eq!(before.instant.map(EpochMillis::value), Some(86_399_999));
    assert_eq!(
        after.date,
        parse_date("1970-01-02").expect("valid rollover date")
    );
    assert_eq!(after.source_id, "health:after-midnight");
    assert_eq!(after.instant.map(EpochMillis::value), Some(86_400_000));

    let year_rollover = [
        event("health:after-year", 1_956_528_000_000),
        event("health:before-year", 1_956_527_999_999),
    ];
    let next_result = calendar(&year_rollover, &[], &[], &[]);
    let [next_before, next_after] = next_result.dated() else {
        panic!("expected two events across year end");
    };
    assert_eq!(next_before.source_id, "health:before-year");
    assert_eq!(
        next_before.date,
        parse_date("2031-12-31").expect("valid year end")
    );
    assert_eq!(next_after.source_id, "health:after-year");
    assert_eq!(
        next_after.date,
        parse_date("2032-01-01").expect("valid first date of year")
    );

    let changes = [
        event("health:last-representable", 253_402_300_799_999),
        event("health:successor", 253_402_300_800_000),
    ];
    let calendar_result = calendar(&changes, &[], &[], &[]);
    let ([dated], [undated]) = (calendar_result.dated(), calendar_result.undated()) else {
        panic!("expected one representable date and its undated successor");
    };
    assert_eq!(dated.source_id, "health:last-representable");
    assert_eq!(
        dated.date,
        parse_date("9999-12-31").expect("last supported date")
    );
    assert_eq!(undated.source_id, "health:successor");
    assert_eq!(
        undated.instant.map(EpochMillis::value),
        Some(253_402_300_800_000)
    );
    assert_eq!(
        undated.end_instant.map(EpochMillis::value),
        Some(253_402_304_400_000)
    );
    assert_eq!(undated.cause, UndatedCause::UnrepresentableInstant);
}

#[test]
fn unknown_sort_keys_have_a_shared_source_and_target_byte_limit() {
    use inventory_assessment::ops::maintenance_calendar::MAX_UNKNOWN_KEY_BYTES;
    let target = "t".repeat(MAX_UNKNOWN_KEY_BYTES - 1);
    let row = |source_id| LifecycleSignal::Unknown {
        source_id,
        kind: MilestoneKind::Block,
        date: None,
        target: Some(target.as_str()),
    };
    let valid = [row("a")];
    let too_long = [row("a"), row("ab")];
    assert_eq!(
        build_calendar_entries(&[], &too_long, &[], &[]),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_UNKNOWN_KEY_BYTES
        })
    );
    let recovered = calendar(&[], &valid, &[], &[]);
    assert_eq!(recovered.undated().len(), 1);
    assert_eq!(
        recovered.undated()[0].target,
        CalendarTarget::UnknownLifecycle(Some(target.as_str()))
    );
}
#[test]
fn unknown_lifecycle_rejects_oversized_source_id_after_successful_build() {
    let date = Some(parse_date("2031-04-05").expect("valid calendar date"));
    let valid_source_id = "x".repeat(MAX_SOURCE_ID_BYTES);
    let valid = [LifecycleSignal::Unknown {
        source_id: &valid_source_id,
        kind: MilestoneKind::Block,
        date,
        target: None,
    }];
    let successful =
        build_calendar_entries(&[], &valid, &[], &[]).expect("maximum source ID is accepted");

    assert_eq!(successful.dated().len(), 1);
    assert_eq!(successful.dated()[0].source_id, valid_source_id);
    assert!(successful.undated().is_empty());
    assert!(successful.rejected().is_empty());

    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    let oversized = [LifecycleSignal::Unknown {
        source_id: &oversized_source_id,
        kind: MilestoneKind::Block,
        date,
        target: None,
    }];
    let rejected = build_calendar_entries(&[], &oversized, &[], &[])
        .expect("oversized source ID is represented as rejected");

    assert!(rejected.dated().is_empty());
    assert!(rejected.undated().is_empty());
    assert_eq!(rejected.rejected().len(), 1);
    assert_eq!(rejected.rejected()[0].source_id, oversized_source_id);
    assert_eq!(
        rejected.rejected()[0].cause,
        inventory_assessment::ops::maintenance_calendar::RejectedCause::SourceIdTooLong
    );
}

#[test]
fn rejected_source_ids_order_by_the_last_byte_before_target() -> Result<(), CalendarBuildError> {
    let prefix = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    let higher = format!("{prefix}z");
    let lower = format!("{prefix}a");
    let signals =
        [(&higher, "a"), (&lower, "z")].map(|(source_id, target)| LifecycleSignal::Unknown {
            source_id: source_id.as_str(),
            kind: MilestoneKind::Block,
            date: None,
            target: Some(target),
        });
    let result = build_calendar_entries(&[], &signals, &[], &[])?;
    assert!(
        result
            .rejected()
            .iter()
            .map(|row| row.source_id)
            .eq([lower.as_str(), higher.as_str()])
    );
    assert!(result.dated().is_empty());
    assert!(result.undated().is_empty());
    Ok(())
}

#[test]
fn calendar_entry_limit_accepts_maximum_and_rejects_adjacent_input() {
    let date = Some(parse_date("2031-04-05").expect("valid calendar date"));
    let lifecycle = std::iter::repeat_with(|| LifecycleSignal::Unknown {
        source_id: "lifecycle:bounded",
        kind: MilestoneKind::Block,
        date,
        target: Some("runtime:bounded"),
    })
    .take(4_097)
    .collect::<Vec<_>>();

    let accepted = calendar(&[], &lifecycle[..4_096], &[], &[]);
    assert_eq!(accepted.dated().len(), 4_096);
    assert!(accepted.undated().is_empty());
    assert!(accepted.rejected().is_empty());

    assert_eq!(
        build_calendar_entries(&[], &lifecycle, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded { limit: 4_096 })
    );
    assert_eq!(calendar(&[], &lifecycle[..4_096], &[], &[]), accepted);
}

#[test]
fn standard_only_eks_counts_missing_extended_dates_toward_the_same_limit() {
    let milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-04-05",
        extended_support_end: None,
    })
    .expect("valid standard-only EKS milestone");
    let signal = EksLifecycleSignal::new(&milestone, "eks:standard").expect("valid EKS source");
    let mut lifecycle = std::iter::repeat_with(|| LifecycleSignal::Eks(&signal))
        .take(MAX_CALENDAR_ENTRIES / 2)
        .collect::<Vec<_>>();
    let accepted = calendar(&[], &lifecycle, &[], &[]);
    assert_eq!(accepted.dated().len(), MAX_CALENDAR_ENTRIES / 2);
    assert_eq!(accepted.undated().len(), MAX_CALENDAR_ENTRIES / 2);
    assert!(accepted.rejected().is_empty());
    drop(accepted);
    lifecycle.push(LifecycleSignal::Unknown {
        source_id: "",
        kind: MilestoneKind::Block,
        date: None,
        target: None,
    });
    assert_eq!(
        build_calendar_entries(&[], &lifecycle, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES
        })
    );
    let recovered = calendar(&[], &lifecycle[MAX_CALENDAR_ENTRIES / 2 - 1..], &[], &[]);
    assert_eq!(recovered.dated().len(), 1);
    assert_eq!(recovered.undated().len(), 1);
    assert_eq!(
        recovered.dated()[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        recovered.undated()[0].kind,
        CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
    );
    assert_eq!(recovered.rejected().len(), 1);
    assert_eq!(recovered.rejected()[0].source_id, "");
}

#[test]
fn eks_milestone_expansion_respects_total_entry_limit() {
    let milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-04-05",
        extended_support_end: Some("2031-10-05"),
    })
    .expect("valid EKS milestone");
    let signal = EksLifecycleSignal::new(&milestone, "eks:bounded").expect("valid EKS source");
    let lifecycle = std::iter::repeat_with(|| LifecycleSignal::Eks(&signal))
        .take(MAX_CALENDAR_ENTRIES / 2)
        .collect::<Vec<_>>();

    let accepted = calendar(&[], &lifecycle, &[], &[]);
    assert_eq!(accepted.dated().len(), MAX_CALENDAR_ENTRIES);
    assert!(accepted.undated().is_empty());
    assert!(accepted.rejected().is_empty());

    let oversized = std::iter::repeat_with(|| LifecycleSignal::Eks(&signal))
        .take(MAX_CALENDAR_ENTRIES / 2 + 1)
        .collect::<Vec<_>>();
    assert_eq!(
        build_calendar_entries(&[], &oversized, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES,
        })
    );
}

#[test]
fn lambda_block_rows_retain_both_runtime_targets_in_a_stable_order() {
    let first = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:block:published",
    })
    .expect("valid Lambda block");
    let second = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "nodejs22.x",
        kind: MilestoneKind::Block,
        date: "2031-06-05",
        source_id: "lambda:block:published",
    })
    .expect("valid Lambda block");
    let forward = [
        LifecycleSignal::Lambda(&first),
        LifecycleSignal::Lambda(&second),
    ];
    let reverse = [
        LifecycleSignal::Lambda(&second),
        LifecycleSignal::Lambda(&first),
    ];
    let expected = calendar(&[], &forward, &[], &[]);
    let actual = calendar(&[], &reverse, &[], &[]);
    let date = parse_date("2031-06-05").expect("published Lambda block date");

    assert_eq!(expected, actual);
    assert_eq!(expected.dated().len(), 2);
    assert!(expected.undated().is_empty());
    assert_eq!(expected.dated()[0].source_id, "lambda:block:published");
    assert_eq!(expected.dated()[1].source_id, "lambda:block:published");
    assert_eq!(expected.dated()[0].date, first.date());
    assert_eq!(expected.dated()[1].date, second.date());
    assert_eq!(expected.dated()[0].date, date);
    assert_eq!(expected.dated()[1].date, date);
    assert_eq!(
        expected.dated()[0].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        expected.dated()[1].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        expected.dated()[0].target,
        CalendarTarget::LambdaRuntime(second.runtime())
    );
    assert_eq!(
        expected.dated()[1].target,
        CalendarTarget::LambdaRuntime(first.runtime())
    );
}

#[test]
fn rds_tied_versions_are_both_retained_without_key_merging() {
    let major = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:mysql:8.4-family",
    })
    .expect("valid MySQL major version");
    let patch = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:mysql:8.4-family",
    })
    .expect("valid MySQL patch version");
    let forward = [LifecycleSignal::Rds(&patch), LifecycleSignal::Rds(&major)];
    let reverse = [LifecycleSignal::Rds(&major), LifecycleSignal::Rds(&patch)];
    let expected = calendar(&[], &forward, &[], &[]);
    let actual = calendar(&[], &reverse, &[], &[]);
    let date = parse_date("2031-04-05").expect("tied RDS milestone date");

    assert_eq!(expected, actual);
    assert_eq!(expected.dated().len(), 2);
    assert!(expected.undated().is_empty());
    assert_eq!(expected.dated()[0].date, major.date());
    assert_eq!(expected.dated()[1].date, patch.date());
    assert_eq!(expected.dated()[0].date, date);
    assert_eq!(expected.dated()[1].date, date);
    assert_eq!(
        expected.dated()[0].kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        expected.dated()[1].kind,
        CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
    );
    assert_eq!(
        expected.dated()[0].target,
        CalendarTarget::RdsEngine {
            engine: major.engine(),
            version: major.version(),
        }
    );
    assert_eq!(
        expected.dated()[1].target,
        CalendarTarget::RdsEngine {
            engine: patch.engine(),
            version: patch.version(),
        }
    );
}

#[test]
fn invalid_source_identity_is_rejected_after_a_successful_consuming_build() {
    let changes = [event("health:valid", 1_933_156_800_125)];
    let successful = calendar(&changes, &[], &[], &[]);
    assert_eq!(successful.dated().len(), 1);
    assert!(successful.undated().is_empty());
    assert!(successful.rejected().is_empty());
    assert_eq!(successful.dated()[0].source_id, "health:valid");

    let oversized_source_id = "x".repeat(MAX_SOURCE_ID_BYTES + 1);
    assert_eq!(
        try_event("", 1_933_156_800_125),
        Err(HealthEvidenceError::InvalidSource)
    );
    assert_eq!(
        try_event(&oversized_source_id, 1_933_156_800_125),
        Err(HealthEvidenceError::InvalidSource)
    );

    let invalid_retirement = parse_retirement_notice(&RetirementNoticeRecord {
        service: " \t",
        feature_version: "v1",
        notice_id: "notice:invalid",
        effective: Some("2031-04-05"),
        resource: None,
    });
    assert_eq!(
        invalid_retirement,
        Err(RetirementInputError::IncompleteNotice)
    );
}

#[test]
fn missing_expiry_is_distinct_from_an_unrepresentable_instant() {
    let unknown = expiry("acm:unknown", None);
    let unknown_expiries = [unknown];
    let adverse = calendar(&[], &[], &unknown_expiries, &[]);

    assert!(adverse.dated().is_empty());
    assert_eq!(adverse.undated().len(), 1);
    assert_eq!(adverse.undated()[0].source_id, "acm:unknown");
    assert_eq!(adverse.undated()[0].cause, UndatedCause::UnknownExpiry);
    assert!(adverse.rejected().is_empty());
    assert_eq!(
        adverse.undated()[0].kind,
        CalendarSignalKind::CertificateExpiry
    );

    let unrepresentable = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: "health:invalid-instant".to_owned(),
        status: HealthEventStatus::Scheduled,
        affected_resources: None,
        region: Region::parse("us-east-1").expect("valid region"),
        start: EpochMillis::new(i64::MAX).expect("outside calendar range"),
        end: None,
    })
    .expect("valid health change");
    let changes = [unrepresentable];
    let unrepresentable_calendar = calendar(&changes, &[], &[], &[]);

    assert!(unrepresentable_calendar.dated().is_empty());
    assert_eq!(unrepresentable_calendar.undated().len(), 1);
    assert_eq!(
        unrepresentable_calendar.undated()[0].source_id,
        "health:invalid-instant"
    );
    assert_eq!(
        unrepresentable_calendar.undated()[0].cause,
        UndatedCause::UnrepresentableInstant
    );
    assert!(unrepresentable_calendar.rejected().is_empty());
}
