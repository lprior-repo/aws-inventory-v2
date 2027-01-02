use super::*;
use inventory_core::inventory::{AccountId, Kind, ResourceId, ResourceKey};
use proptest::prelude::*;

const HEALTH_START_MILLIS: i64 = 1_933_156_800_000;
const CERTIFICATE_EXPIRY_TIMESTAMP: &str = "2031-04-05T12:00:00.125Z";
const CERTIFICATE_EXPIRY_MILLIS: i64 = 1_933_156_800_125;

struct LifecycleCase {
    source_id: String,
    target: String,
    date: Option<inventory_assessment::ops::calendar::CalendarDate>,
}

fn multisets_equal<T: PartialEq>(mut actual: Vec<T>, expected: Vec<T>) -> bool {
    for expected_row in expected {
        let Some(position) = actual
            .iter()
            .position(|actual_row| actual_row == &expected_row)
        else {
            return false;
        };
        actual.swap_remove(position);
    }
    actual.is_empty()
}

fn health_without_end(source_id: String, start_millis: i64) -> ScheduledChange {
    health_change(source_id, start_millis, None)
}

fn health_change(source_id: String, start_millis: i64, end_millis: Option<i64>) -> ScheduledChange {
    ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id,
        status: HealthEventStatus::Unknown,
        affected_resources: None,
        region: Region::parse("us-east-1").expect("valid test region"),
        start: EpochMillis::new(start_millis).expect("valid test start"),
        end: end_millis.map(|millis| EpochMillis::new(millis).expect("valid test end")),
    })
    .expect("valid health change")
}

fn health_resource(id: &str) -> ResourceKey {
    health_resource_with("123456789012", "us-east-1", "AWS::Test::Node", id)
}

fn health_resource_with(account: &str, region: &str, kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(account).expect("valid test account"),
        region: Region::parse(region).expect("valid test key region"),
        kind: Kind::parse(kind).expect("valid test resource kind"),
        id: ResourceId::parse(id).expect("valid test resource identifier"),
    }
}

fn health_change_with_resources(
    source_id: String,
    start_millis: i64,
    resources: Option<Vec<ResourceKey>>,
) -> ScheduledChange {
    health_change_with_event_region(source_id, start_millis, "us-east-1", resources)
}

fn health_change_with_event_region(
    source_id: String,
    start_millis: i64,
    event_region: &str,
    resources: Option<Vec<ResourceKey>>,
) -> ScheduledChange {
    ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id,
        status: HealthEventStatus::Unknown,
        affected_resources: resources,
        region: Region::parse(event_region).expect("valid test event region"),
        start: EpochMillis::new(start_millis).expect("valid test start"),
        end: None,
    })
    .expect("valid health change")
}

fn lifecycle_signals<'a>(
    cases: impl Iterator<Item = &'a LifecycleCase>,
) -> Vec<LifecycleSignal<'a>> {
    cases
        .map(|case| LifecycleSignal::Unknown {
            source_id: &case.source_id,
            kind: MilestoneKind::Block,
            date: case.date,
            target: Some(&case.target),
        })
        .collect()
}

#[test]
fn duplicate_health_rows_are_retained_and_ordered_by_deadline() {
    let start = HEALTH_START_MILLIS;
    let early_deadline = start + 10;
    let late_deadline = start + 20;
    let early = health_change("health:duplicate".to_owned(), start, Some(early_deadline));
    let late = health_change("health:duplicate".to_owned(), start, Some(late_deadline));
    let changes = [late.clone(), early.clone(), early, late];

    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("duplicate health rows fit the calendar limit");
    let actual_deadlines = calendar
        .dated()
        .iter()
        .map(|entry| entry.end_instant.map(EpochMillis::value))
        .collect::<Vec<_>>();

    assert_eq!(calendar.dated().len(), changes.len());
    assert_eq!(calendar.undated().len(), 0);
    assert_eq!(calendar.rejected().len(), 0);
    assert!(calendar.dated().iter().all(|entry| {
        entry.source_id == "health:duplicate"
            && entry.instant.map(EpochMillis::value) == Some(start)
    }));
    assert_eq!(
        actual_deadlines,
        [
            Some(early_deadline),
            Some(early_deadline),
            Some(late_deadline),
            Some(late_deadline),
        ]
    );
}

#[test]
fn health_rows_sort_start_before_deadline_and_deadline_within_equal_start() {
    use inventory_assessment::ops::maintenance_calendar::CalendarEntry;

    let source_id = "health:ordering";
    let date = parse_date("2031-04-05").expect("valid calendar date");
    let region = Region::parse("us-east-1").expect("valid test region");
    let expected_row = |start_millis: i64, end_millis: i64| CalendarEntry {
        date,
        instant: Some(EpochMillis::new(start_millis).expect("valid expected start")),
        end_instant: Some(EpochMillis::new(end_millis).expect("valid expected deadline")),
        kind: CalendarSignalKind::HealthChange {
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Unknown,
            delivery: Default::default(),
        },
        source_id,
        target: CalendarTarget::HealthChange {
            event_arn: HEALTH_ARN,
            region: &region,
            resources: None,
        },
    };

    for (starts, deadlines) in [
        (
            [HEALTH_START_MILLIS, HEALTH_START_MILLIS + 20],
            [HEALTH_START_MILLIS + 40, HEALTH_START_MILLIS + 30],
        ),
        (
            [HEALTH_START_MILLIS, HEALTH_START_MILLIS],
            [HEALTH_START_MILLIS + 10, HEALTH_START_MILLIS + 20],
        ),
    ] {
        let changes = [
            health_change(source_id.to_owned(), starts[0], Some(deadlines[0])),
            health_change(source_id.to_owned(), starts[1], Some(deadlines[1])),
        ];
        let reversed = [changes[1].clone(), changes[0].clone()];
        let expected = [
            expected_row(starts[0], deadlines[0]),
            expected_row(starts[1], deadlines[1]),
        ];

        for input in [&changes[..], &reversed[..]] {
            let calendar = build_calendar_entries(input, &[], &[], &[])
                .expect("ordered Health rows fit the calendar limit");
            assert!(calendar.undated().is_empty());
            assert!(calendar.rejected().is_empty());
            assert_eq!(calendar.dated(), expected.as_slice());
        }
    }
}

#[test]
fn equal_id_health_rows_sort_by_full_resource_targets_for_dated_and_undated_signals() {
    let expected_region = Region::parse("us-east-1").expect("valid expected region");
    let expected_date = parse_date("2031-04-05").expect("valid expected date");

    for start_millis in [HEALTH_START_MILLIS, i64::MAX] {
        let changes = [
            health_change_with_resources(
                "health:duplicate".to_owned(),
                start_millis,
                Some(vec![health_resource("common"), health_resource("z")]),
            ),
            health_change_with_resources(
                "health:duplicate".to_owned(),
                start_millis,
                Some(vec![health_resource("common"), health_resource("a")]),
            ),
        ];
        let reversed_changes = [changes[1].clone(), changes[0].clone()];

        for input in [&changes[..], &reversed_changes[..]] {
            let calendar = build_calendar_entries(input, &[], &[], &[])
                .expect("health rows with shared resource prefixes fit the calendar limit");
            assert!(calendar.rejected().is_empty());

            if start_millis == HEALTH_START_MILLIS {
                assert_eq!(calendar.dated().len(), 2);
                assert!(calendar.undated().is_empty());
                for (entry, suffix) in calendar.dated().iter().zip(["a", "z"]) {
                    let expected_resources = [health_resource("common"), health_resource(suffix)];
                    assert_eq!(entry.date, expected_date);
                    assert_eq!(entry.source_id, "health:duplicate");
                    assert_eq!(entry.instant.map(EpochMillis::value), Some(start_millis));
                    assert_eq!(entry.end_instant, None);
                    assert_eq!(
                        entry.kind,
                        CalendarSignalKind::HealthChange {
                            category: HealthEventCategory::ScheduledChange,
                            status: HealthEventStatus::Unknown,
                            delivery: Default::default(),
                        }
                    );
                    assert_eq!(
                        entry.target,
                        CalendarTarget::HealthChange {
                            event_arn: HEALTH_ARN,
                            region: &expected_region,
                            resources: Some(&expected_resources),
                        }
                    );
                }
            } else {
                assert!(calendar.dated().is_empty());
                assert_eq!(calendar.undated().len(), 2);
                for (signal, suffix) in calendar.undated().iter().zip(["a", "z"]) {
                    let expected_resources = [health_resource("common"), health_resource(suffix)];
                    assert_eq!(signal.source_id, "health:duplicate");
                    assert_eq!(signal.cause, UndatedCause::UnrepresentableInstant);
                    assert_eq!(signal.instant.map(EpochMillis::value), Some(start_millis));
                    assert_eq!(signal.end_instant, None);
                    assert_eq!(
                        signal.kind,
                        CalendarSignalKind::HealthChange {
                            category: HealthEventCategory::ScheduledChange,
                            status: HealthEventStatus::Unknown,
                            delivery: Default::default(),
                        }
                    );
                    assert_eq!(
                        signal.target,
                        CalendarTarget::HealthChange {
                            event_arn: HEALTH_ARN,
                            region: &expected_region,
                            resources: Some(&expected_resources),
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn equal_id_health_rows_sort_by_full_resource_identity_and_presence() {
    let cases = [
        (
            Some(vec![health_resource_with(
                "999999999999",
                "us-east-1",
                "AWS::Test::Node",
                "a",
            )]),
            Some(vec![health_resource_with(
                "111111111111",
                "us-east-1",
                "AWS::Test::Node",
                "z",
            )]),
            true,
        ),
        (
            Some(vec![health_resource_with(
                "123456789012",
                "us-west-2",
                "AWS::Test::Node",
                "a",
            )]),
            Some(vec![health_resource_with(
                "123456789012",
                "us-east-1",
                "AWS::Test::Node",
                "z",
            )]),
            true,
        ),
        (
            Some(vec![health_resource_with(
                "123456789012",
                "us-east-1",
                "AWS::Zulu::Node",
                "a",
            )]),
            Some(vec![health_resource_with(
                "123456789012",
                "us-east-1",
                "AWS::Alpha::Node",
                "z",
            )]),
            true,
        ),
        (None, Some(Vec::new()), false),
    ];

    for (left_resources, right_resources, right_sorts_first) in cases {
        let expected = if right_sorts_first {
            [right_resources.as_deref(), left_resources.as_deref()]
        } else {
            [left_resources.as_deref(), right_resources.as_deref()]
        };

        for start_millis in [HEALTH_START_MILLIS, i64::MAX] {
            let changes = [
                health_change_with_resources(
                    "health:duplicate".to_owned(),
                    start_millis,
                    left_resources.clone(),
                ),
                health_change_with_resources(
                    "health:duplicate".to_owned(),
                    start_millis,
                    right_resources.clone(),
                ),
            ];

            for reversed in [false, true] {
                let ordered = if reversed {
                    [changes[1].clone(), changes[0].clone()]
                } else {
                    [changes[0].clone(), changes[1].clone()]
                };
                let calendar = build_calendar_entries(&ordered, &[], &[], &[])
                    .expect("equal-id Health rows fit the calendar limit");
                assert!(calendar.rejected().is_empty());

                let actual = if start_millis == HEALTH_START_MILLIS {
                    assert_eq!(calendar.dated().len(), 2);
                    assert!(calendar.undated().is_empty());
                    calendar
                        .dated()
                        .iter()
                        .map(|entry| match &entry.target {
                            CalendarTarget::HealthChange { resources, .. } => *resources,
                            target => panic!("unexpected Health target: {target:?}"),
                        })
                        .collect::<Vec<_>>()
                } else {
                    assert!(calendar.dated().is_empty());
                    assert_eq!(calendar.undated().len(), 2);
                    calendar
                        .undated()
                        .iter()
                        .map(|signal| match &signal.target {
                            CalendarTarget::HealthChange { resources, .. } => *resources,
                            target => panic!("unexpected Health target: {target:?}"),
                        })
                        .collect::<Vec<_>>()
                };

                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn equal_id_health_rows_sort_by_event_region_before_resource_targets() {
    for start_millis in [HEALTH_START_MILLIS, i64::MAX] {
        let changes = [
            health_change_with_event_region(
                "health:duplicate".to_owned(),
                start_millis,
                "us-east-1",
                Some(vec![health_resource("z")]),
            ),
            health_change_with_event_region(
                "health:duplicate".to_owned(),
                start_millis,
                "us-west-2",
                Some(vec![health_resource("a")]),
            ),
        ];

        for reversed in [false, true] {
            let ordered = if reversed {
                [changes[1].clone(), changes[0].clone()]
            } else {
                [changes[0].clone(), changes[1].clone()]
            };
            let calendar = build_calendar_entries(&ordered, &[], &[], &[])
                .expect("same-ARN health rows with opposing event-region and resource order fit");
            assert!(calendar.rejected().is_empty());

            let expected = [("us-east-1", "z"), ("us-west-2", "a")];
            if start_millis == HEALTH_START_MILLIS {
                assert_eq!(calendar.dated().len(), 2);
                assert!(calendar.undated().is_empty());
                for (entry, (region, resource_id)) in calendar.dated().iter().zip(expected) {
                    let expected_region = Region::parse(region).expect("valid expected region");
                    let expected_resources = [health_resource(resource_id)];
                    assert_eq!(
                        entry.target,
                        CalendarTarget::HealthChange {
                            event_arn: HEALTH_ARN,
                            region: &expected_region,
                            resources: Some(&expected_resources),
                        }
                    );
                }
            } else {
                assert!(calendar.dated().is_empty());
                assert_eq!(calendar.undated().len(), 2);
                for (signal, (region, resource_id)) in calendar.undated().iter().zip(expected) {
                    let expected_region = Region::parse(region).expect("valid expected region");
                    let expected_resources = [health_resource(resource_id)];
                    assert_eq!(
                        signal.target,
                        CalendarTarget::HealthChange {
                            event_arn: HEALTH_ARN,
                            region: &expected_region,
                            resources: Some(&expected_resources),
                        }
                    );
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA10_14),
        ..ProptestConfig::default()
    })]

    #[test]
    fn multi_source_permutations_conserve_dated_and_undated_rows(
        rows in prop::collection::vec((0_u8..4, 0_u16..1_000, 0_u16..1_000, any::<bool>()), 1..9)
    ) {
        let date = parse_date("2031-04-05").expect("valid calendar date");
        let mut changes = vec![
            health_without_end("health:repeat".to_owned(), HEALTH_START_MILLIS),
            health_without_end("health:repeat".to_owned(), HEALTH_START_MILLIS),
        ];
        let mut expiries_mask_00 = vec![
            expiry("acm:repeat", None),
            expiry("acm:repeat", None),
        ];
        let mut expiries_mask_01 = vec![
            expiry("acm:repeat", Some(CERTIFICATE_EXPIRY_TIMESTAMP)),
            expiry("acm:repeat", Some(CERTIFICATE_EXPIRY_TIMESTAMP)),
        ];
        let mut expiries_mixed = vec![
            expiry("acm:repeat", None),
            expiry("acm:repeat", Some(CERTIFICATE_EXPIRY_TIMESTAMP)),
            expiry("acm:repeat", None),
            expiry("acm:repeat", Some(CERTIFICATE_EXPIRY_TIMESTAMP)),
        ];
        let mut lifecycle_cases = vec![
            LifecycleCase {
                source_id: "lifecycle:dated".to_owned(),
                target: "runtime:dated".to_owned(),
                date: Some(date),
            },
            LifecycleCase {
                source_id: "lifecycle:undated".to_owned(),
                target: "runtime:undated".to_owned(),
                date: None,
            },
        ];

        for (id, offset, deadline_offset, lifecycle_is_dated) in rows {
            let health_source = format!("health:{id}");
            let start_millis = HEALTH_START_MILLIS + i64::from(offset);
            changes.push(health_change(
                health_source,
                start_millis,
                Some(start_millis + i64::from(deadline_offset)),
            ));

            let certificate_source = format!("acm:{id}");
            expiries_mask_00.push(expiry(&certificate_source, None));
            expiries_mask_01.push(expiry(
                &certificate_source,
                Some(CERTIFICATE_EXPIRY_TIMESTAMP),
            ));
            expiries_mixed.push(expiry(&certificate_source, None));
            expiries_mixed.push(expiry(
                &certificate_source,
                Some(CERTIFICATE_EXPIRY_TIMESTAMP),
            ));

            lifecycle_cases.push(LifecycleCase {
                source_id: format!("lifecycle:{id}"),
                target: format!("runtime:{id}"),
                date: lifecycle_is_dated.then_some(date),
            });
        }

        let forward_lifecycle = lifecycle_signals(lifecycle_cases.iter());
        let reversed_lifecycle = lifecycle_signals(lifecycle_cases.iter().rev());
        let forward_mask_00 = build_calendar_entries(
            &changes,
            &forward_lifecycle,
            &expiries_mask_00,
            &[],
        )
        .expect("generated rows fit the calendar limit");
        let forward_mask_01 = build_calendar_entries(
            &changes,
            &forward_lifecycle,
            &expiries_mask_01,
            &[],
        )
        .expect("generated rows fit the calendar limit");
        let reversed_changes = changes.iter().rev().cloned().collect::<Vec<_>>();
        let reversed_expiries_mask_00 = expiries_mask_00.iter().rev().cloned().collect::<Vec<_>>();
        let reversed_expiries_mask_01 = expiries_mask_01.iter().rev().cloned().collect::<Vec<_>>();
        let reversed_expiries_mixed = expiries_mixed.iter().rev().cloned().collect::<Vec<_>>();
        let reversed_mask_00 = build_calendar_entries(
            &reversed_changes,
            &reversed_lifecycle,
            &reversed_expiries_mask_00,
            &[],
        )
        .expect("reversed generated rows fit the calendar limit");
        let reversed_mask_01 = build_calendar_entries(
            &reversed_changes,
            &reversed_lifecycle,
            &reversed_expiries_mask_01,
            &[],
        )
        .expect("reversed generated rows fit the calendar limit");
        let forward_mixed = build_calendar_entries(
            &changes,
            &forward_lifecycle,
            &expiries_mixed,
            &[],
        )
        .expect("mixed generated certificate rows fit the calendar limit");
        let reversed_mixed = build_calendar_entries(
            &reversed_changes,
            &reversed_lifecycle,
            &reversed_expiries_mixed,
            &[],
        )
        .expect("reversed mixed generated rows fit the calendar limit");

        prop_assert_eq!(&forward_mask_00, &reversed_mask_00);
        prop_assert_eq!(&forward_mixed, &reversed_mixed);
        prop_assert_eq!(&forward_mask_01, &reversed_mask_01);
        let lifecycle_dated_count = lifecycle_cases
            .iter()
            .filter(|case| case.date.is_some())
            .count();
        prop_assert_eq!(
            forward_mask_00.dated().len(),
            changes.len() + lifecycle_dated_count
        );
        prop_assert_eq!(
            forward_mask_00.undated().len(),
            expiries_mask_00.len() + lifecycle_cases.len() - lifecycle_dated_count
        );
        prop_assert!(forward_mask_00.rejected().is_empty());
        prop_assert_eq!(
            forward_mask_01.dated().len(),
            changes.len() + lifecycle_dated_count + expiries_mask_01.len()
        );
        prop_assert_eq!(
            forward_mask_01.undated().len(),
            lifecycle_cases.len() - lifecycle_dated_count
        );
        prop_assert!(forward_mask_01.rejected().is_empty());
        prop_assert_eq!(
            forward_mixed.dated().len(),
            changes.len() + lifecycle_dated_count + expiries_mask_01.len()
        );
        prop_assert_eq!(
            forward_mixed.undated().len(),
            expiries_mask_00.len() + lifecycle_cases.len() - lifecycle_dated_count
        );
        prop_assert!(forward_mixed.rejected().is_empty());

        let expected_expiry_date = parse_date("2031-04-05").expect("valid expiry date");
        let expected_expiry_instant =
            EpochMillis::new(CERTIFICATE_EXPIRY_MILLIS).expect("valid expected expiry");
        let expected_mixed_dated_certificates = expiries_mask_01
            .iter()
            .map(|certificate| {
                (
                    expected_expiry_date,
                    Some(CERTIFICATE_EXPIRY_MILLIS),
                    None,
                    CalendarSignalKind::CertificateExpiry,
                    certificate.source().as_str(),
                    CalendarTarget::Certificate(certificate.certificate_id()),
                )
            })
            .collect::<Vec<_>>();
        let actual_mixed_dated_certificates = forward_mixed
            .dated()
            .iter()
            .filter(|entry| matches!(entry.kind, CalendarSignalKind::CertificateExpiry))
            .map(|entry| {
                (
                    entry.date,
                    entry.instant.map(EpochMillis::value),
                    entry.end_instant.map(EpochMillis::value),
                    entry.kind.clone(),
                    entry.source_id,
                    entry.target.clone(),
                )
            })
            .collect::<Vec<_>>();
        prop_assert!(multisets_equal(
            actual_mixed_dated_certificates,
            expected_mixed_dated_certificates,
        ));
        let expected_mixed_undated_certificates = expiries_mask_00
            .iter()
            .map(|certificate| {
                (
                    UndatedCause::UnknownExpiry,
                    None,
                    None,
                    CalendarSignalKind::CertificateExpiry,
                    certificate.source().as_str(),
                    CalendarTarget::Certificate(certificate.certificate_id()),
                )
            })
            .collect::<Vec<_>>();
        let actual_mixed_undated_certificates = forward_mixed
            .undated()
            .iter()
            .filter(|signal| {
                matches!(signal.kind, CalendarSignalKind::CertificateExpiry)
            })
            .map(|signal| {
                (
                    signal.cause.clone(),
                    signal.instant.map(EpochMillis::value),
                    signal.end_instant.map(EpochMillis::value),
                    signal.kind.clone(),
                    signal.source_id,
                    signal.target.clone(),
                )
            })
            .collect::<Vec<_>>();
        prop_assert!(multisets_equal(
            actual_mixed_undated_certificates,
            expected_mixed_undated_certificates,
        ));

        let mut expected_dated_sources = changes
            .iter()
            .map(|change| change.source_id().to_owned())
            .collect::<Vec<_>>();
        expected_dated_sources.extend(
            lifecycle_cases
                .iter()
                .filter(|case| case.date.is_some())
                .map(|case| case.source_id.clone()),
        );
        expected_dated_sources.sort_unstable();
        let mut actual_dated_sources = forward_mask_00
            .dated()
            .iter()
            .map(|entry| entry.source_id.to_owned())
            .collect::<Vec<_>>();
        actual_dated_sources.sort_unstable();
        prop_assert_eq!(&actual_dated_sources, &expected_dated_sources);

        let mut expected_undated_sources = expiries_mask_00
            .iter()
            .map(|certificate| certificate.source().as_str().to_owned())
            .collect::<Vec<_>>();
        expected_undated_sources.extend(
            lifecycle_cases
                .iter()
                .filter(|case| case.date.is_none())
                .map(|case| case.source_id.clone()),
        );
        expected_undated_sources.sort_unstable();
        let mut actual_undated_sources = forward_mask_00
            .undated()
            .iter()
            .map(|signal| signal.source_id.to_owned())
            .collect::<Vec<_>>();
        actual_undated_sources.sort_unstable();
        prop_assert_eq!(actual_undated_sources, expected_undated_sources);

        let mut expected_mask_01_dated_sources = expected_dated_sources;
        expected_mask_01_dated_sources.extend(
            expiries_mask_01
                .iter()
                .map(|certificate| certificate.source().as_str().to_owned()),
        );
        expected_mask_01_dated_sources.sort_unstable();
        let mut actual_mask_01_dated_sources = forward_mask_01
            .dated()
            .iter()
            .map(|entry| entry.source_id.to_owned())
            .collect::<Vec<_>>();
        actual_mask_01_dated_sources.sort_unstable();
        prop_assert_eq!(actual_mask_01_dated_sources, expected_mask_01_dated_sources);

        let mut expected_mask_01_undated_sources = lifecycle_cases
            .iter()
            .filter(|case| case.date.is_none())
            .map(|case| case.source_id.clone())
            .collect::<Vec<_>>();
        expected_mask_01_undated_sources.sort_unstable();
        let mut actual_mask_01_undated_sources = forward_mask_01
            .undated()
            .iter()
            .map(|signal| signal.source_id.to_owned())
            .collect::<Vec<_>>();
        actual_mask_01_undated_sources.sort_unstable();
        prop_assert_eq!(actual_mask_01_undated_sources, expected_mask_01_undated_sources);

        let mut expected_health_rows = changes
            .iter()
            .map(|change| {
                (
                    change.source_id().to_owned(),
                    Some(change.start().value()),
                    change.end().map(EpochMillis::value),
                )
            })
            .collect::<Vec<_>>();
        expected_health_rows.sort_unstable();
        let mut actual_health_rows = forward_mask_00
            .dated()
            .iter()
            .filter(|entry| matches!(entry.kind, CalendarSignalKind::HealthChange { .. }))
            .map(|entry| {
                (
                    entry.source_id.to_owned(),
                    entry.instant.map(EpochMillis::value),
                    entry.end_instant.map(EpochMillis::value),
                )
            })
            .collect::<Vec<_>>();
        actual_health_rows.sort_unstable();
        prop_assert_eq!(&actual_health_rows, &expected_health_rows);

        let mut actual_mask_01_health_rows = forward_mask_01
            .dated()
            .iter()
            .filter(|entry| matches!(entry.kind, CalendarSignalKind::HealthChange { .. }))
            .map(|entry| {
                (
                    entry.source_id.to_owned(),
                    entry.instant.map(EpochMillis::value),
                    entry.end_instant.map(EpochMillis::value),
                )
            })
            .collect::<Vec<_>>();
        actual_mask_01_health_rows.sort_unstable();
        prop_assert_eq!(&actual_mask_01_health_rows, &expected_health_rows);

        for change in &changes {
            for calendar in [&forward_mask_00, &forward_mask_01] {
                let change_is_retained = calendar.dated().iter().any(|entry| {
                    entry.source_id == change.source_id()
                        && entry.date == date
                        && entry.instant == Some(change.start())
                        && entry.end_instant == change.end()
                        && entry.kind == (CalendarSignalKind::HealthChange {
                            category: HealthEventCategory::ScheduledChange,
                            status: HealthEventStatus::Unknown,
                            delivery: Default::default(),
                        })
                        && entry.target
                            == (CalendarTarget::HealthChange {
                                event_arn: change.event_arn(),
                                region: change.region(),
                                resources: change.affected_resources(),
                            })
                });
                prop_assert!(change_is_retained, "health change was omitted");
            }
        }

        for certificate in &expiries_mask_00 {
            let certificate_is_retained = forward_mask_00.undated().iter().any(|signal| {
                signal.source_id == certificate.source().as_str()
                    && signal.cause == UndatedCause::UnknownExpiry
                    && signal.instant.is_none()
                    && signal.end_instant.is_none()
                    && signal.kind == CalendarSignalKind::CertificateExpiry
                    && signal.target == CalendarTarget::Certificate(certificate.certificate_id())
            });
            prop_assert!(certificate_is_retained, "unknown expiry was omitted");
        }

        for certificate in &expiries_mask_01 {
            let certificate_is_retained = forward_mask_01.dated().iter().any(|entry| {
                entry.source_id == certificate.source().as_str()
                    && entry.date == expected_expiry_date
                    && entry.instant == Some(expected_expiry_instant)
                    && entry.end_instant.is_none()
                    && entry.kind == CalendarSignalKind::CertificateExpiry
                    && entry.target == CalendarTarget::Certificate(certificate.certificate_id())
            });
            prop_assert!(certificate_is_retained, "known expiry was omitted or altered");
        }

        for case in &lifecycle_cases {
            for calendar in [&forward_mask_00, &forward_mask_01] {
                let lifecycle_is_retained = match case.date {
                    Some(expected_date) => calendar.dated().iter().any(|entry| {
                        entry.source_id == case.source_id
                            && entry.date == expected_date
                            && entry.instant.is_none()
                            && entry.end_instant.is_none()
                            && entry.kind
                                == CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
                            && entry.target
                                == CalendarTarget::UnknownLifecycle(Some(&case.target))
                    }),
                    None => calendar.undated().iter().any(|signal| {
                        signal.source_id == case.source_id
                            && signal.cause == UndatedCause::UnknownDate
                            && signal.instant.is_none()
                            && signal.end_instant.is_none()
                            && signal.kind
                                == CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
                            && signal.target
                                == CalendarTarget::UnknownLifecycle(Some(&case.target))
                    }),
                };
                prop_assert!(lifecycle_is_retained, "lifecycle signal was omitted");
            }
        }
    }
}
