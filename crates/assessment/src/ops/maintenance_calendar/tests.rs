use super::{
    CalendarBuild, CalendarBuildError, CalendarDestination, CalendarEntry, CalendarSignalKind,
    CalendarTarget, LifecycleSignal, MAX_CALENDAR_ENTRIES, MAX_HEALTH_KEY_BYTES,
    MAX_RETIREMENT_KEY_BYTES, MAX_SOURCE_ID_BYTES, RejectedCause, RejectedSignal, UndatedCause,
    UndatedRetirementError, UndatedRetirementSignal, UndatedSignal, build_calendar_entries,
    record_retirement_key_bytes,
};
use crate::ops::calendar::MilestoneKind;
use crate::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiries,
};
use crate::ops::health_change::{
    HealthEventCategory, HealthEventDelivery, HealthEventStatus, ScheduledChange,
    ScheduledChangeInput,
};
use crate::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};
use std::{error::Error, mem::discriminant};
use time::{Date, Month};

const EXPIRY_SOURCE: &str = "acm:certificate:calendar-reservation";

fn replacement_expiries(
    known: &str,
    unknown: &str,
    timestamp: &str,
) -> Result<Vec<CertificateExpiry>, Box<dyn Error>> {
    Ok(parse_certificate_expiries(vec![
        CertificateEvidence {
            certificate_id: known.into(),
            not_after: Some(timestamp.into()),
            source: CertificateExpirySource::new(EXPIRY_SOURCE.into())?,
        },
        CertificateEvidence {
            certificate_id: unknown.into(),
            not_after: None,
            source: CertificateExpirySource::new(EXPIRY_SOURCE.into())?,
        },
    ])?)
}

fn assert_replacement_projections(
    calendar: &CalendarBuild<'_>,
    (known, day, millis): (&str, u8, i64),
    unknown: &str,
    rejected: &str,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        calendar.dated(),
        &[CalendarEntry {
            date: Date::from_calendar_date(1970, Month::January, day)?,
            instant: Some(EpochMillis::new(millis)?),
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id: EXPIRY_SOURCE,
            target: CalendarTarget::Certificate(known),
        }],
    );
    assert_eq!(
        calendar.undated(),
        &[UndatedSignal {
            instant: None,
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id: EXPIRY_SOURCE,
            cause: UndatedCause::UnknownExpiry,
            target: CalendarTarget::Certificate(unknown),
        }],
    );
    assert_eq!(
        calendar.rejected(),
        &[RejectedSignal {
            kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
            source_id: "",
            cause: RejectedCause::MissingSourceId,
            target: CalendarTarget::UnknownLifecycle(Some(rejected)),
        }],
    );
    Ok(())
}

#[test]
fn calendar_reservation_refusals_preserve_all_projections_and_allow_retry()
-> Result<(), Box<dyn Error>> {
    let rejected = |target: &'static str| {
        [LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Block,
            date: None,
            target: Some(target),
        }]
    };
    let before =
        replacement_expiries("before-known", "before-unknown", "1970-01-01T00:00:00.125Z")?;
    let before_lifecycle = rejected("before-rejected");
    let after = replacement_expiries("after-known", "after-unknown", "1970-01-02T00:00:00.250Z")?;
    let after_lifecycle = rejected("after-rejected");
    let assert_before = |calendar: &CalendarBuild<'_>| {
        assert_replacement_projections(
            calendar,
            ("before-known", 1, 125),
            "before-unknown",
            "before-rejected",
        )
    };

    for (bucket, name) in [
        (CalendarDestination::Dated, "dated"),
        (CalendarDestination::Undated, "undated"),
        (CalendarDestination::Rejected, "rejected"),
    ] {
        let mut calendar = CalendarBuild::default();
        calendar.replace(&[], &before_lifecycle, &before, &[])?;
        assert_before(&calendar)?;

        let mut reached = false;
        let reservation_count = |destination, count| {
            assert_eq!(count, 1, "preflight for {name} refusal");
            if discriminant(&destination) == discriminant(&bucket) {
                reached = true;
                usize::MAX
            } else {
                count
            }
        };
        let failure = calendar.replace_with_reservations(
            &[],
            &after_lifecycle,
            &after,
            &[],
            reservation_count,
        );
        assert_eq!(failure, Err(CalendarBuildError::Allocation), "{name}");
        assert!(reached, "did not reach the {name} reservation");
        assert_before(&calendar)?;

        calendar.replace(&[], &after_lifecycle, &after, &[])?;
        assert_replacement_projections(
            &calendar,
            ("after-known", 2, 86_400_250),
            "after-unknown",
            "after-rejected",
        )?;
    }
    Ok(())
}

#[test]
fn retirement_sort_key_budget_is_aggregate_and_allows_a_large_individual_id()
-> Result<(), Box<dyn Error>> {
    let source_id = "x".repeat(MAX_SOURCE_ID_BYTES);
    let mut total = 0;
    for _ in 0..MAX_CALENDAR_ENTRIES {
        record_retirement_key_bytes(&mut total, &source_id, "", "", None)?;
    }
    assert_eq!(total, MAX_RETIREMENT_KEY_BYTES);
    assert!(matches!(
        record_retirement_key_bytes(&mut total, "x", "", "", None),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES
        })
    ));

    let notice_id = "n".repeat(MAX_SOURCE_ID_BYTES.saturating_add(1));
    let record = RetirementNoticeRecord {
        notice_id: &notice_id,
        service: "service",
        feature_version: "version",
        resource: None,
        effective: Some("2031-04-05"),
    };
    let notices = [parse_retirement_notice(&record)?];
    let calendar = build_calendar_entries(&[], &[], &[], &notices)?;
    assert!(matches!(&*calendar.dated, [entry] if entry.source_id == notice_id));
    Ok(())
}

#[test]
fn dated_retirement_keys_obey_the_raw_byte_budget() -> Result<(), Box<dyn Error>> {
    let resource = "r".repeat(MAX_RETIREMENT_KEY_BYTES.saturating_sub(3));
    let record = RetirementNoticeRecord {
        notice_id: "d",
        service: "s",
        feature_version: "v",
        resource: Some(&resource),
        effective: Some("2031-04-05"),
    };
    let exact = [parse_retirement_notice(&record)?];
    let result = build_calendar_entries(&[], &[], &[], &exact)?;
    assert_eq!(result.dated.len(), 1);
    assert!(result.undated.is_empty());

    let over_record = RetirementNoticeRecord {
        notice_id: "dd",
        ..record
    };
    assert!(matches!(
        parse_retirement_notice(&over_record),
        Err(RetirementInputError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES
        })
    ));
    Ok(())
}

#[test]
fn dated_retirement_comparison_budget_is_aggregate_through_the_builder()
-> Result<(), Box<dyn Error>> {
    const RESOURCE_BYTES: usize = MAX_RETIREMENT_KEY_BYTES / 2 - 3;
    let resource = "r".repeat(RESOURCE_BYTES);
    let first_record = RetirementNoticeRecord {
        notice_id: "d",
        service: "s",
        feature_version: "v",
        resource: Some(&resource),
        effective: Some("2031-04-05"),
    };
    let second_record = RetirementNoticeRecord {
        notice_id: "e",
        ..first_record
    };
    let notices = [
        parse_retirement_notice(&first_record)?,
        parse_retirement_notice(&second_record)?,
    ];
    let exact = build_calendar_entries(&[], &[], &[], &notices)?;
    assert_eq!(exact.dated.len(), 2);

    let over_record = RetirementNoticeRecord {
        notice_id: "ee",
        ..first_record
    };
    let over_notices = [
        parse_retirement_notice(&first_record)?,
        parse_retirement_notice(&over_record)?,
    ];
    assert!(matches!(
        build_calendar_entries(&[], &[], &[], &over_notices),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES
        })
    ));
    Ok(())
}

#[test]
fn undated_retirement_keys_obey_the_raw_byte_budget_before_validation() -> Result<(), Box<dyn Error>>
{
    const KEY_LEN: usize = MAX_RETIREMENT_KEY_BYTES / 2 - 3;
    let comparison_bytes = "r".repeat(MAX_RETIREMENT_KEY_BYTES.saturating_add(1));
    let first_record = RetirementNoticeRecord {
        notice_id: "u",
        service: "s",
        feature_version: "v",
        resource: Some(comparison_bytes.get(..KEY_LEN).ok_or("first key slice")?),
        effective: None,
    };
    let second_record = RetirementNoticeRecord {
        resource: Some(
            comparison_bytes
                .get(1..KEY_LEN.saturating_add(1))
                .ok_or("second key slice")?,
        ),
        ..first_record
    };
    let first = UndatedRetirementSignal::parse(&first_record)?.ok_or("first undated signal")?;
    let second = UndatedRetirementSignal::parse(&second_record)?.ok_or("second undated signal")?;
    let exact = [
        LifecycleSignal::UndatedRetirement(&first),
        LifecycleSignal::UndatedRetirement(&second),
    ];
    let result = build_calendar_entries(&[], &exact, &[], &[])?;
    assert_eq!(result.undated.len(), 2);
    assert!(result.dated.is_empty());

    let over_record = RetirementNoticeRecord {
        resource: Some(
            comparison_bytes
                .get(..KEY_LEN.saturating_add(1))
                .ok_or("over-budget key slice")?,
        ),
        ..first_record
    };
    let over = UndatedRetirementSignal::parse(&over_record)?.ok_or("over-budget undated signal")?;
    let inner_over = [
        LifecycleSignal::UndatedRetirement(&over),
        LifecycleSignal::UndatedRetirement(&second),
    ];
    assert!(matches!(
        build_calendar_entries(&[], &inner_over, &[], &[]),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES
        })
    ));

    let oversized_records = [
        RetirementNoticeRecord {
            notice_id: &comparison_bytes,
            service: "s",
            feature_version: "v",
            resource: None,
            effective: Some("not-a-date"),
        },
        RetirementNoticeRecord {
            notice_id: "n",
            service: &comparison_bytes,
            feature_version: "v",
            resource: None,
            effective: Some("not-a-date"),
        },
        RetirementNoticeRecord {
            notice_id: "n",
            service: "s",
            feature_version: &comparison_bytes,
            resource: None,
            effective: Some("not-a-date"),
        },
        RetirementNoticeRecord {
            notice_id: "n",
            service: "s",
            feature_version: "v",
            resource: Some(&comparison_bytes),
            effective: Some("not-a-date"),
        },
    ];
    for record in &oversized_records {
        assert!(matches!(
            UndatedRetirementSignal::parse(record),
            Err(UndatedRetirementError::ComparisonLimitExceeded {
                limit: MAX_RETIREMENT_KEY_BYTES
            })
        ));
    }

    let malformed_record = RetirementNoticeRecord {
        notice_id: "n",
        service: "s",
        feature_version: "v",
        resource: None,
        effective: Some("not-a-date"),
    };
    assert!(matches!(
        UndatedRetirementSignal::parse(&malformed_record),
        Err(UndatedRetirementError::RetirementInput(
            super::RetirementInputError::Date(
                crate::ops::calendar::LifecycleInputError::InvalidDate
            )
        ))
    ));
    Ok(())
}

#[test]
fn dated_and_undated_retirement_keys_share_one_budget_and_recover_after_rejection()
-> Result<(), Box<dyn Error>> {
    let comparison_bytes = "r".repeat(MAX_RETIREMENT_KEY_BYTES.saturating_sub(6));
    let undated_record = RetirementNoticeRecord {
        notice_id: "u",
        service: "s",
        feature_version: "v",
        resource: Some(&comparison_bytes),
        effective: None,
    };
    let undated = UndatedRetirementSignal::parse(&undated_record)?.ok_or("undated retirement")?;
    let lifecycle = [LifecycleSignal::UndatedRetirement(&undated)];
    let dated_record = RetirementNoticeRecord {
        notice_id: "d",
        service: "s",
        feature_version: "v",
        resource: None,
        effective: Some("2031-04-05"),
    };
    let dated = [parse_retirement_notice(&dated_record)?];
    let exact = build_calendar_entries(&[], &lifecycle, &[], &dated)?;
    assert_eq!(exact.dated.len(), 1);
    assert_eq!(exact.undated.len(), 1);

    let over_record = RetirementNoticeRecord {
        notice_id: "dd",
        ..dated_record
    };
    let over = [parse_retirement_notice(&over_record)?];
    assert!(matches!(
        build_calendar_entries(&[], &lifecycle, &[], &over),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES
        })
    ));
    assert_eq!(build_calendar_entries(&[], &lifecycle, &[], &dated)?, exact);
    Ok(())
}

#[test]
fn expanded_entry_limit_preserves_the_limit_and_rejects_the_next_entry()
-> Result<(), Box<dyn Error>> {
    let make_signals = |count| {
        std::iter::repeat_with(|| LifecycleSignal::Unknown {
            source_id: "source",
            kind: MilestoneKind::Block,
            date: Some(Date::MIN),
            target: None,
        })
        .take(count)
        .collect::<Vec<_>>()
    };
    let at_limit = make_signals(MAX_CALENDAR_ENTRIES);
    let calendar = build_calendar_entries(&[], &at_limit, &[], &[])?;
    assert_eq!(calendar.dated.len(), MAX_CALENDAR_ENTRIES);
    assert!(calendar.undated.is_empty());
    assert!(calendar.rejected.is_empty());
    assert!(calendar.dated.iter().all(|entry| {
        entry.date == Date::MIN
            && entry.source_id == "source"
            && entry.kind == CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
            && entry.target == CalendarTarget::UnknownLifecycle(None)
    }));

    let over_limit = make_signals(MAX_CALENDAR_ENTRIES.saturating_add(1));
    assert!(matches!(
        build_calendar_entries(&[], &over_limit, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES
        })
    ));
    Ok(())
}

#[test]
fn eks_expansion_counts_both_support_deadlines_toward_the_limit() -> Result<(), Box<dyn Error>> {
    use super::EksLifecycleSignal;
    use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};

    let milestone = parse_eks_milestone(&EksCalendarRow {
        version: "1.30",
        standard_support_end: "2031-04-05",
        extended_support_end: Some("2031-04-06"),
    })?;
    let signal = EksLifecycleSignal::new(&milestone, "eks")?;
    let mut at_limit = std::iter::repeat_with(|| LifecycleSignal::Unknown {
        source_id: "source",
        kind: MilestoneKind::Block,
        date: Some(Date::MIN),
        target: None,
    })
    .take(MAX_CALENDAR_ENTRIES.saturating_sub(2))
    .collect::<Vec<_>>();
    at_limit.push(LifecycleSignal::Eks(&signal));

    let calendar = build_calendar_entries(&[], &at_limit, &[], &[])?;
    assert_eq!(calendar.dated.len(), MAX_CALENDAR_ENTRIES);
    assert!(calendar.dated.iter().any(|entry| {
        entry.kind == CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
            && entry.date.to_calendar_date() == (2031, Month::April, 5)
            && entry.source_id == "eks"
    }));
    assert!(calendar.dated.iter().any(|entry| {
        entry.kind == CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
            && entry.date.to_calendar_date() == (2031, Month::April, 6)
            && entry.source_id == "eks"
    }));

    let mut over_limit = std::iter::repeat_with(|| LifecycleSignal::Unknown {
        source_id: "source",
        kind: MilestoneKind::Block,
        date: Some(Date::MIN),
        target: None,
    })
    .take(MAX_CALENDAR_ENTRIES.saturating_sub(1))
    .collect::<Vec<_>>();
    over_limit.push(LifecycleSignal::Eks(&signal));
    assert!(matches!(
        build_calendar_entries(&[], &over_limit, &[], &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES
        })
    ));
    Ok(())
}

fn health_budget_changes(undated_source: &str) -> Result<[ScheduledChange; 2], Box<dyn Error>> {
    const ARN: &str = "arn:aws:health:us-east-1::event/EC2/TYPE/ID";
    const ACCOUNT: &str = "123456789012";
    const RESOURCE_REGION: &str = "us-east-1";
    const KIND: &str = "AWS::Test::Node";
    const HEALTH_KEY_LIMIT: usize = 16 * 1024 * 1024;
    const RESOURCE_BYTES: usize = 4096;
    const RESOURCES_PER_CHANGE: usize = HEALTH_KEY_LIMIT / RESOURCE_BYTES / 2;
    const ID_BYTES: usize = RESOURCE_BYTES - ACCOUNT.len() - RESOURCE_REGION.len() - KIND.len();
    const SHORT_ID_BYTES: usize = ID_BYTES - 2 * (ARN.len() + "health".len() + "global".len());

    let target = ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(RESOURCE_REGION)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(&"x".repeat(ID_BYTES))?,
    };
    let short_target = ResourceKey {
        id: ResourceId::parse(&"x".repeat(SHORT_ID_BYTES))?,
        ..target.clone()
    };
    let dated = ScheduledChange::new(ScheduledChangeInput {
        event_arn: ARN.into(),
        source_id: "health".into(),
        status: HealthEventStatus::Scheduled,
        affected_resources: Some(vec![target.clone(); RESOURCES_PER_CHANGE]),
        region: Region::Global,
        start: EpochMillis::new(0)?,
        end: None,
    })?;
    let mut undated_targets = vec![target; RESOURCES_PER_CHANGE.saturating_sub(1)];
    undated_targets.push(short_target);
    let undated = ScheduledChange::new(ScheduledChangeInput {
        event_arn: ARN.into(),
        source_id: undated_source.into(),
        status: HealthEventStatus::Scheduled,
        affected_resources: Some(undated_targets),
        region: Region::Global,
        start: EpochMillis::new(i64::MAX)?,
        end: None,
    })?;
    Ok([dated, undated])
}

#[test]
fn dated_and_undated_health_keys_share_the_sixteen_mib_limit() -> Result<(), Box<dyn Error>> {
    const ARN: &str = "arn:aws:health:us-east-1::event/EC2/TYPE/ID";
    const SOURCE: &str = "health";
    const HEALTH_KEY_LIMIT: usize = 16 * 1024 * 1024;

    {
        let mut exact_changes = health_budget_changes(SOURCE)?;
        for permutation in 0..2 {
            if permutation == 1 {
                exact_changes.swap(0, 1);
            }
            let exact = build_calendar_entries(&exact_changes, &[], &[], &[])?;
            let ([dated_entry], [undated_entry]) = (exact.dated(), exact.undated()) else {
                return Err("expected exactly one dated and one undated Health signal".into());
            };
            assert_eq!(dated_entry.date, time::OffsetDateTime::UNIX_EPOCH.date());
            assert_eq!(dated_entry.source_id, SOURCE);
            assert_eq!(undated_entry.source_id, SOURCE);
            assert_eq!(undated_entry.cause, UndatedCause::UnrepresentableInstant);
            assert!(exact.rejected.is_empty());
            if permutation == 0 {
                for (actual, change) in [&dated_entry.target, &undated_entry.target]
                    .into_iter()
                    .zip(&exact_changes)
                {
                    assert_eq!(
                        *actual,
                        CalendarTarget::HealthChange {
                            event_arn: ARN,
                            region: &Region::Global,
                            resources: change.affected_resources(),
                        }
                    );
                }
            }
        }
    }

    let mut over_changes = health_budget_changes("healthx")?;
    for permutation in 0..2 {
        if permutation == 1 {
            over_changes.swap(0, 1);
        }
        assert!(matches!(
            build_calendar_entries(&over_changes, &[], &[], &[]),
            Err(CalendarBuildError::ComparisonLimitExceeded {
                limit: MAX_HEALTH_KEY_BYTES,
            })
        ));
    }
    assert_eq!(MAX_HEALTH_KEY_BYTES, HEALTH_KEY_LIMIT);
    Ok(())
}

#[test]
fn tied_health_rows_order_by_resources_without_changing_the_targets() -> Result<(), Box<dyn Error>>
{
    const ARN: &str = "arn:aws:health:global::event/EC2/CHANGE/tied";
    const SOURCE: &str = "health:tied";
    let start = EpochMillis::new(0)?;
    let end = EpochMillis::new(1_000)?;
    let change = |id: &str| -> Result<_, Box<dyn Error>> {
        let key = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::Test::Node")?,
            id: ResourceId::parse(id)?,
        };
        Ok(ScheduledChange::new(ScheduledChangeInput {
            event_arn: ARN.into(),
            source_id: SOURCE.into(),
            status: HealthEventStatus::Scheduled,
            affected_resources: Some(vec![key]),
            region: Region::Global,
            start,
            end: Some(end),
        })?)
    };
    let mut changes = [change("z")?, change("a")?];
    for reverse in [true, false] {
        let [left, right] = &changes;
        let expected = if reverse {
            [right, left]
        } else {
            [left, right]
        };
        let calendar = build_calendar_entries(&changes, &[], &[], &[])?;
        let [first, second] = calendar.dated() else {
            return Err("expected both dated Health rows".into());
        };
        for (entry, input) in [first, second].into_iter().zip(expected) {
            assert_eq!(entry.date, time::OffsetDateTime::UNIX_EPOCH.date());
            assert_eq!(entry.source_id, SOURCE);
            assert_eq!(entry.instant, Some(start));
            assert_eq!(entry.end_instant, Some(end));
            assert_eq!(
                entry.kind,
                CalendarSignalKind::HealthChange {
                    category: HealthEventCategory::ScheduledChange,
                    status: HealthEventStatus::Scheduled,
                    delivery: HealthEventDelivery::default(),
                },
            );
            assert_eq!(
                entry.target,
                CalendarTarget::HealthChange {
                    event_arn: ARN,
                    region: &Region::Global,
                    resources: input.affected_resources(),
                },
            );
        }
        assert!(calendar.undated.is_empty());
        assert!(calendar.rejected.is_empty());
        changes.swap(0, 1);
    }
    Ok(())
}
