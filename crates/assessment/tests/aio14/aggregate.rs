use super::*;
use inventory_core::inventory::{AccountId, Kind, ResourceId, ResourceKey};

fn assert_lambda_publication(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected_date: &str,
    expected_source_id: &str,
    expected_runtime: &str,
) {
    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(
        calendar.dated()[0].date,
        parse_date(expected_date).expect("valid expected date")
    );
    assert_eq!(calendar.dated()[0].instant, None);
    assert_eq!(calendar.dated()[0].end_instant, None);
    assert_eq!(
        calendar.dated()[0].kind,
        CalendarSignalKind::LambdaLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(calendar.dated()[0].source_id, expected_source_id);
    let CalendarTarget::LambdaRuntime(runtime) = &calendar.dated()[0].target else {
        panic!("expected Lambda runtime target");
    };
    assert_eq!(runtime.as_str(), expected_runtime);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
}

#[test]
fn lambda_calendar_consumer_recovers_after_budget_rejection_without_stale_output() {
    let accepted = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.13",
        kind: MilestoneKind::Deprecation,
        date: "2031-06-05",
        source_id: "lambda:replay:budget",
    })
    .expect("valid Lambda milestone");
    let accepted_signals = [LifecycleSignal::Lambda(&accepted)];
    let first = build_calendar_entries(&[], &accepted_signals, &[], &[])
        .expect("valid milestone is admitted");
    assert_lambda_publication(&first, "2031-06-05", "lambda:replay:budget", "python3.13");

    let oversized_target = "t".repeat(2 * MAX_SOURCE_ID_BYTES);
    let over_budget = LifecycleSignal::Unknown {
        source_id: "lambda:replay:budget",
        kind: MilestoneKind::Deprecation,
        date: None,
        target: Some(&oversized_target),
    };
    assert_eq!(
        build_calendar_entries(&[], &[over_budget], &[], &[]),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: 2 * MAX_SOURCE_ID_BYTES,
        })
    );
    assert_lambda_publication(&first, "2031-06-05", "lambda:replay:budget", "python3.13");

    let recovery = parse_lambda_milestone(&LambdaCalendarRow {
        runtime: "python3.14",
        kind: MilestoneKind::Deprecation,
        date: "2032-07-06",
        source_id: "lambda:replay:budget",
    })
    .expect("valid recovery milestone");
    let recovery_signals = [LifecycleSignal::Lambda(&recovery)];
    let recovered = build_calendar_entries(&[], &recovery_signals, &[], &[])
        .expect("valid milestone recovers after budget rejection");
    assert_lambda_publication(
        &recovered,
        "2032-07-06",
        "lambda:replay:budget",
        "python3.14",
    );
}

fn assert_health_publication(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected_source_ids: &[&str],
) {
    assert_eq!(calendar.dated().len(), expected_source_ids.len());
    for (entry, expected_source_id) in calendar.dated().iter().zip(expected_source_ids) {
        assert_eq!(entry.source_id, *expected_source_id);
        assert_eq!(
            entry.date,
            parse_date("2031-04-05").expect("valid expected Health date")
        );
        assert!(matches!(
            &entry.kind,
            CalendarSignalKind::HealthChange { .. }
        ));
        let CalendarTarget::HealthChange { event_arn, .. } = &entry.target else {
            panic!("expected Health change target");
        };
        assert_eq!(*event_arn, HEALTH_ARN);
    }
    assert!(
        calendar
            .dated()
            .windows(2)
            .all(|entries| entries[0].date == entries[1].date)
    );
}

fn assert_undated_unknown(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected_source_id: &str,
    expected_target: &str,
) {
    assert_eq!(calendar.undated().len(), 1);
    assert_eq!(calendar.undated()[0].source_id, expected_source_id);
    assert_eq!(calendar.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(
        calendar.undated()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        calendar.undated()[0].target,
        CalendarTarget::UnknownLifecycle(Some(expected_target))
    );
    assert_eq!(calendar.undated()[0].instant, None);
    assert_eq!(calendar.undated()[0].end_instant, None);
}

fn assert_missing_source_rejection(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected_target: &str,
) {
    assert_eq!(calendar.rejected().len(), 1);
    assert_eq!(calendar.rejected()[0].source_id, "");
    assert_eq!(
        calendar.rejected()[0].cause,
        inventory_assessment::ops::maintenance_calendar::RejectedCause::MissingSourceId
    );
    assert_eq!(
        calendar.rejected()[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        calendar.rejected()[0].target,
        CalendarTarget::UnknownLifecycle(Some(expected_target))
    );
}

const HEALTH_TARGETS: usize = 4096;
const TARGETS_PER_EVENT: usize = HEALTH_TARGETS / 2;
const HEALTH_START: i64 = 1_933_156_800_000;

fn health_target_bytes(changes: &[ScheduledChange]) -> usize {
    changes
        .iter()
        .map(|change| {
            change.source_id().len()
                + change.event_arn().len()
                + change.region().as_str().len()
                + change
                    .affected_resources()
                    .unwrap_or_default()
                    .iter()
                    .map(|resource| {
                        resource.account.as_str().len()
                            + resource.region.as_str().len()
                            + resource.kind.as_str().len()
                            + resource.id.as_str().len()
                    })
                    .sum::<usize>()
        })
        .sum()
}

fn health_resources_for_bytes(
    target_bytes: usize,
    source_ids: &[&str; 2],
    region: &Region,
) -> [Vec<ResourceKey>; 2] {
    let account = AccountId::parse("123456789012").expect("valid account");
    let key_region = Region::parse("us-east-1").expect("valid key region");
    let kind = Kind::parse("AWS::Test::Node").expect("valid resource kind");
    let fixed_key_bytes = account.as_str().len() + key_region.as_str().len() + kind.as_str().len();
    let metadata_bytes = source_ids
        .iter()
        .map(|source_id| HEALTH_ARN.len() + source_id.len() + region.as_str().len())
        .sum::<usize>();
    let id_bytes = target_bytes
        .checked_sub(metadata_bytes + HEALTH_TARGETS * fixed_key_bytes)
        .expect("budget leaves room for every resource identifier");
    let base_id_bytes = id_bytes / HEALTH_TARGETS;
    let longer_ids = id_bytes % HEALTH_TARGETS;
    assert!(base_id_bytes > 0 && base_id_bytes + 1 <= 4096);

    let mut resources = [
        Vec::with_capacity(TARGETS_PER_EVENT),
        Vec::with_capacity(TARGETS_PER_EVENT),
    ];
    let base_id = "x".repeat(base_id_bytes);
    let base_resource = ResourceKey {
        account: account.clone(),
        region: key_region.clone(),
        kind: kind.clone(),
        id: ResourceId::parse(&base_id).expect("valid resource identifier"),
    };
    let longer_id = "y".repeat(base_id_bytes + 1);
    let longer_resource = ResourceKey {
        account: account.clone(),
        region: key_region.clone(),
        kind: kind.clone(),
        id: ResourceId::parse(&longer_id).expect("valid resource identifier"),
    };
    let [first_resources, second_resources] = &mut resources;
    for index in 0..HEALTH_TARGETS {
        let resource = if index < longer_ids {
            &longer_resource
        } else {
            &base_resource
        };
        if index < TARGETS_PER_EVENT {
            first_resources.push(resource.clone());
        } else {
            second_resources.push(resource.clone());
        }
    }
    resources
}

fn changes_with_health_target_bytes(target_bytes: usize) -> [ScheduledChange; 2] {
    let source_ids = ["health:aggregate:first", "health:aggregate:second"];
    let region = Region::parse("us-east-1").expect("valid test region");
    let [first_resources, second_resources] =
        health_resources_for_bytes(target_bytes, &source_ids, &region);
    let start = EpochMillis::new(HEALTH_START).expect("valid start instant");
    let end = EpochMillis::new(HEALTH_START + 3_600_000).expect("valid end instant");
    let first = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: source_ids[0].to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: Some(first_resources),
        region: region.clone(),
        start,
        end: Some(end),
    })
    .expect("first event is within its individual evidence budget");
    let second = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: source_ids[1].to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: Some(second_resources),
        region,
        start,
        end: Some(end),
    })
    .expect("second event is within its individual evidence budget");
    [first, second]
}

#[test]
fn health_targets_accept_one_and_exact_16_mib_then_reject_one_byte_over_and_recover() {
    let one = [event("health:one", HEALTH_START)];
    let single = build_calendar_entries(&one, &[], &[], &[]).expect("one Health target admitted");
    assert_eq!(single.dated().len(), 1);
    assert_eq!(single.dated()[0].source_id, "health:one");
    assert!(single.undated().is_empty());
    assert!(single.rejected().is_empty());

    assert_eq!(MAX_HEALTH_KEY_BYTES, 16 * 1024 * 1024);
    let exact_changes = changes_with_health_target_bytes(MAX_HEALTH_KEY_BYTES);
    assert_eq!(health_target_bytes(&exact_changes), MAX_HEALTH_KEY_BYTES);
    let exact_signals = [
        LifecycleSignal::Unknown {
            source_id: "health:aggregate:undated",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime:aggregate:undated"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Deprecation,
            date: Some(parse_date("2031-04-09").expect("valid rejected signal date")),
            target: Some("runtime:aggregate:rejected"),
        },
    ];
    let mut publisher = inventory_assessment::ops::maintenance_calendar::CalendarBuild::default();
    publisher
        .replace(&exact_changes, &exact_signals, &[], &[])
        .expect("joint exact-cap calendar publication succeeds");
    assert_health_publication(
        &publisher,
        &["health:aggregate:first", "health:aggregate:second"],
    );
    assert_undated_unknown(
        &publisher,
        "health:aggregate:undated",
        "runtime:aggregate:undated",
    );
    assert_missing_source_rejection(&publisher, "runtime:aggregate:rejected");

    let previous = publisher.clone();
    let over_changes = changes_with_health_target_bytes(MAX_HEALTH_KEY_BYTES + 1);
    assert_eq!(health_target_bytes(&over_changes), MAX_HEALTH_KEY_BYTES + 1);
    let oversized_target = "t".repeat(2 * MAX_SOURCE_ID_BYTES);
    let overflow_signals = [LifecycleSignal::Unknown {
        source_id: "health:aggregate:overflow",
        kind: MilestoneKind::Block,
        date: None,
        target: Some(&oversized_target),
    }];
    assert_eq!(
        publisher.replace(&over_changes, &overflow_signals, &[], &[]),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_HEALTH_KEY_BYTES,
        })
    );
    assert_eq!(publisher.dated(), previous.dated());
    assert_eq!(publisher.undated(), previous.undated());
    assert_eq!(publisher.rejected(), previous.rejected());

    let recovered = [event("health:aggregate:recovery", HEALTH_START)];
    let recovery_signals = [
        LifecycleSignal::Unknown {
            source_id: "health:aggregate:recovery:undated",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime:recovery:undated"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Deprecation,
            date: Some(parse_date("2031-04-10").expect("valid recovery rejection date")),
            target: Some("runtime:recovery:rejected"),
        },
    ];
    publisher
        .replace(&recovered, &recovery_signals, &[], &[])
        .expect("distinct valid publication recovers after aggregate rejection");
    assert_health_publication(&publisher, &["health:aggregate:recovery"]);
    assert_undated_unknown(
        &publisher,
        "health:aggregate:recovery:undated",
        "runtime:recovery:undated",
    );
    assert_missing_source_rejection(&publisher, "runtime:recovery:rejected");
}
