use inventory_assessment::ops::{
    health_change, instant,
    maintenance_calendar::{CalendarSignalKind, CalendarTarget, build_calendar_entries},
};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

fn resource_key() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account id"),
        region: Region::parse("us-west-2").expect("valid region"),
        kind: Kind::parse("AWS::Test::Node").expect("valid kind"),
        id: ResourceId::parse("n1").expect("valid resource id"),
    }
}

fn valid_event() -> health_change::HealthEventRecord {
    health_change::HealthEventRecord {
        event_arn: String::from("arn:test:health:e1"),
        source_id: String::from("health:record:1"),
        category: health_change::HealthEventCategory::ScheduledChange,
        status: health_change::HealthEventStatus::Scheduled,
        affected_resources: Some(vec![resource_key()]),
        region: Region::parse("us-west-2").expect("valid region"),
        start: String::from("2031-04-05T12:00:00Z"),
        end: Some(String::from("2031-04-05T13:00:00Z")),
    }
}

#[test]
fn scheduled_health_event_preserves_arn_target_region_and_utc_interval() {
    let parsed = health_change::parse_health_change(valid_event()).expect("valid event");
    let event = parsed.expect("scheduled event retained");

    assert_eq!(event.event_arn(), "arn:test:health:e1");
    assert_eq!(
        event.category(),
        health_change::HealthEventCategory::ScheduledChange
    );
    assert_eq!(event.status(), health_change::HealthEventStatus::Scheduled);
    assert_eq!(
        event.affected_resources(),
        Some([resource_key()].as_slice())
    );
    assert_eq!(
        event.region(),
        &Region::parse("us-west-2").expect("valid region")
    );
    assert_eq!(
        event.start(),
        EpochMillis::new(1_933_156_800_000).expect("valid epoch")
    );
    assert_eq!(
        event.end(),
        Some(EpochMillis::new(1_933_160_400_000).expect("valid epoch"))
    );
}

#[test]
fn repeated_health_event_parse_returns_the_same_observable_result() {
    let first = health_change::parse_health_change(valid_event()).expect("first parse");
    let second = health_change::parse_health_change(valid_event()).expect("repeat parse");

    assert_eq!(first, second);
}

#[test]
fn invalid_timestamp_after_success_is_rejected_without_reusing_success() {
    let first = health_change::parse_health_change(valid_event()).expect("valid event");
    assert!(first.is_some());
    let invalid = health_change::HealthEventRecord {
        start: String::from("2031-02-30T12:00:00Z"),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(invalid),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::Start
        ))
    );
}

#[test]
fn invalid_end_timestamp_after_success_is_rejected_with_end_field() {
    let valid = health_change::parse_health_change(valid_event());
    assert!(valid.is_ok());
    let invalid = health_change::HealthEventRecord {
        end: Some(String::from("2031-02-30T13:00:00Z")),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(invalid),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::End
        ))
    );
}

#[test]
fn scheduled_health_interval_accepts_equal_and_adjacent_bounds_and_rejects_reversed() {
    for (start, end, expected) in [
        (
            "2031-04-05T12:00:00Z",
            "2031-04-05T12:00:00Z",
            Ok((1_933_156_800_000, 1_933_156_800_000)),
        ),
        (
            "2031-04-05T12:00:00Z",
            "2031-04-05T12:00:00.001Z",
            Ok((1_933_156_800_000, 1_933_156_800_001)),
        ),
        (
            "2031-04-05T12:00:00.001Z",
            "2031-04-05T12:00:00Z",
            Err(health_change::HealthEvidenceError::ReversedInterval),
        ),
        (
            "2031-04-05T23:59:59.999Z",
            "2031-04-06T01:00:00.001+01:00",
            Ok((1_933_199_999_999, 1_933_200_000_001)),
        ),
    ] {
        let event = health_change::HealthEventRecord {
            start: String::from(start),
            end: Some(String::from(end)),
            ..valid_event()
        };
        match (health_change::parse_health_change(event), expected) {
            (Ok(Some(event)), Ok((start, end))) => {
                assert_eq!(event.start().value(), start);
                assert_eq!(event.end().map(EpochMillis::value), Some(end));
            }
            (Err(error), Err(expected_error)) => assert_eq!(error, expected_error),
            _ => assert!(false, "interval result did not match its expected outcome"),
        }
    }
}

#[test]
fn parsed_health_event_flows_through_calendar_consumer() -> Result<(), String> {
    let ongoing = || health_change::HealthEventRecord {
        status: health_change::HealthEventStatus::Ongoing,
        ..valid_event()
    };
    let parsed = match health_change::parse_health_change(ongoing()) {
        Ok(Some(event)) => event,
        Ok(None) => return Err(String::from("scheduled health event was ignored")),
        Err(error) => return Err(format!("scheduled health event rejected: {error:?}")),
    };
    check_eq!(parsed.status(), health_change::HealthEventStatus::Ongoing);
    let changes = [parsed];
    let calendar = build_calendar_entries(&changes, &[], &[], &[]);

    check_eq!(calendar.dated.len(), 1);
    check!(calendar.undated.is_empty());
    let entry = match calendar.dated.first() {
        Some(entry) => entry,
        None => return Err(String::from("calendar omitted parsed health event")),
    };
    check_eq!(entry.source_id, "health:record:1");
    check_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_933_156_800_000)
    );
    check_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_933_160_400_000)
    );

    check_eq!(
        &entry.kind,
        &CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Ongoing,
        }
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn,
            region,
            resources,
        } => {
            check_eq!(*event_arn, "arn:test:health:e1");
            check_eq!(region.as_str(), "us-west-2");
            check_eq!(*resources, Some([resource_key()].as_slice()));
        }
        _ => return Err(String::from("calendar changed parsed health target")),
    }

    let repeated = match health_change::parse_health_change(ongoing()) {
        Ok(Some(event)) => event,
        Ok(None) => return Err(String::from("repeat scheduled health event was ignored")),
        Err(error) => return Err(format!("repeat scheduled health event rejected: {error:?}")),
    };
    let repeated_calendar = build_calendar_entries(std::slice::from_ref(&repeated), &[], &[], &[]);
    check_eq!(repeated_calendar.dated, calendar.dated);
    check_eq!(repeated_calendar.undated, calendar.undated);

    let invalid = health_change::HealthEventRecord {
        end: Some(String::from("2031-02-30T13:00:00Z")),
        ..valid_event()
    };
    let rejected = health_change::parse_health_change(invalid);
    check_eq!(
        rejected,
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::End
        ))
    );
    let admitted = rejected.ok().flatten();
    let failed = build_calendar_entries(admitted.as_slice(), &[], &[], &[]);
    check_eq!(failed.dated.len(), 0);
    check_eq!(failed.undated.len(), 0);
    check_eq!(failed.rejected.len(), 0);
    let another = health_change::HealthEventRecord {
        source_id: String::from("health:record:2"),
        ..valid_event()
    };
    let next = health_change::parse_health_change(another)
        .map_err(|err| err.to_string())?
        .ok_or("missing second observation")?;
    let distinct = build_calendar_entries(std::slice::from_ref(&next), &[], &[], &[]);
    check_eq!(distinct.dated[0].source_id, "health:record:2");
    check_eq!(distinct.dated[0].target, entry.target);
    for source_id in [String::new(), "x".repeat(4097)] {
        check_eq!(
            health_change::parse_health_change(health_change::HealthEventRecord {
                source_id,
                ..valid_event()
            }),
            Err(health_change::HealthEvidenceError::InvalidSource)
        );
    }
    Ok(())
}

#[test]
fn scheduled_health_event_without_end_reaches_calendar() -> Result<(), String> {
    let input = health_change::HealthEventRecord {
        end: None,
        ..valid_event()
    };
    let event = match health_change::parse_health_change(input) {
        Ok(Some(event)) => event,
        Ok(None) => return Err(String::from("scheduled health event was ignored")),
        Err(error) => return Err(format!("scheduled health event rejected: {error:?}")),
    };
    check_eq!(event.start().value(), 1_933_156_800_000);
    check_eq!(event.end(), None);

    let changes = [event];
    let calendar = build_calendar_entries(&changes, &[], &[], &[]);
    check_eq!(calendar.dated.len(), 1);
    check!(calendar.undated.is_empty());
    let entry = match calendar.dated.first() {
        Some(entry) => entry,
        None => return Err(String::from("calendar omitted parsed health event")),
    };
    check_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_933_156_800_000)
    );
    check_eq!(entry.end_instant, None);
    check_eq!(entry.source_id, "health:record:1");
    match &entry.target {
        CalendarTarget::HealthChange { event_arn, .. } => {
            check_eq!(*event_arn, "arn:test:health:e1");
        }
        _ => return Err(String::from("calendar changed parsed health target")),
    }
    Ok(())
}

#[test]
fn health_calendar_preserves_missing_and_explicitly_empty_targets() -> Result<(), String> {
    for (affected_resources, expected_count) in [(None, None), (Some(Vec::new()), Some(0))] {
        let input = health_change::HealthEventRecord {
            affected_resources,
            ..valid_event()
        };
        let event = match health_change::parse_health_change(input) {
            Ok(Some(event)) => event,
            Ok(None) => return Err(String::from("scheduled health event was ignored")),
            Err(error) => return Err(format!("scheduled health event rejected: {error:?}")),
        };
        let changes = [event];
        let calendar = build_calendar_entries(&changes, &[], &[], &[]);
        let entry = match calendar.dated.first() {
            Some(entry) => entry,
            None => return Err(String::from("calendar omitted parsed health event")),
        };
        match &entry.target {
            CalendarTarget::HealthChange { resources, .. } => {
                check_eq!(resources.map(|resources| resources.len()), expected_count);
            }
            _ => return Err(String::from("calendar changed parsed health target")),
        }
    }
    Ok(())
}

#[test]
fn absent_affected_resource_list_remains_unknown() {
    let event = health_change::HealthEventRecord {
        affected_resources: None,
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event)
            .expect("valid event")
            .expect("scheduled event")
            .affected_resources(),
        None
    );
}

#[test]
fn explicitly_empty_affected_resource_list_remains_empty() {
    let event = health_change::HealthEventRecord {
        affected_resources: Some(Vec::new()),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event)
            .expect("valid event")
            .expect("scheduled event")
            .affected_resources(),
        Some([].as_slice())
    );
}

#[test]
fn empty_scheduled_event_identity_is_rejected() {
    let event = health_change::HealthEventRecord {
        event_arn: String::new(),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event),
        Err(health_change::HealthEvidenceError::EmptyEventArn)
    );
}

#[test]
fn oversized_scheduled_event_identity_is_rejected() {
    let event = health_change::HealthEventRecord {
        event_arn: "x".repeat(4097),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event),
        Err(health_change::HealthEvidenceError::EventArnTooLong)
    );
}

#[test]
fn maximum_length_scheduled_event_identity_is_retained() {
    let event = health_change::HealthEventRecord {
        event_arn: "x".repeat(4096),
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event)
            .expect("maximum-length ARN accepted")
            .expect("scheduled event retained")
            .event_arn()
            .len(),
        4096
    );
}

#[test]
fn unrelated_health_category_is_ignored_before_timestamp_parsing() {
    let event = health_change::HealthEventRecord {
        category: health_change::HealthEventCategory::Other,
        start: String::from("not-a-timestamp"),
        ..valid_event()
    };

    assert_eq!(health_change::parse_health_change(event), Ok(None));
}

#[test]
fn calendar_receives_only_exact_health_instants() {
    for (fraction, exact) in [("1250", true), ("1251", false), ("1250000001", false)] {
        let result = health_change::parse_health_change(health_change::HealthEventRecord {
            start: format!("2031-04-05T12:00:00.{fraction}Z"),
            ..valid_event()
        });
        if !exact {
            assert_eq!(
                result,
                Err(health_change::HealthEvidenceError::InvalidTimestamp(
                    health_change::TimestampField::Start
                ))
            );
        }
        let change = result.ok().flatten();
        let calendar = build_calendar_entries(change.as_slice(), &[], &[], &[]);
        if exact {
            assert_eq!(calendar.dated.len(), 1);
            assert_eq!(
                calendar.dated[0].instant.map(|value| value.value()),
                Some(1_933_156_800_125)
            );
        } else {
            assert!(calendar.dated.is_empty());
            assert!(calendar.undated.is_empty());
        }
    }
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        rng_seed: proptest::test_runner::RngSeed::Fixed(3101),
        ..proptest::test_runner::Config::default()
    })]
    #[test]
    fn exact_fractional_offsets_keep_optional_ends_and_targets(
        millis in 0_u16..1000, zeros in 0_usize..16, end in proptest::bool::ANY, targets in proptest::bool::ANY
    ) {
        let input = health_change::HealthEventRecord {
            start: format!("2031-04-05T14:00:00.{millis:03}{}+02:00", "0".repeat(zeros)),
            end: end.then(|| "2031-04-05T13:00:00.000000Z".to_owned()),
            affected_resources: targets.then(|| vec![resource_key()]),
            ..valid_event()
        };
        let event = health_change::parse_health_change(input)?.expect("scheduled event retained");
        proptest::prop_assert_eq!(event.start().value(), 1_933_156_800_000 + i64::from(millis));
        proptest::prop_assert_eq!(event.end().map(|t| t.value()), end.then_some(1_933_160_400_000));
        let expected = [resource_key()];
        proptest::prop_assert_eq!(event.affected_resources(), targets.then_some(expected.as_slice()));
    }
}

#[test]
fn utc_parser_normalizes_offsets_and_rejects_invalid_or_finer_precision() {
    let utc = instant::parse_utc("2031-04-05T12:00:00.125Z").expect("UTC timestamp");
    let offset = instant::parse_utc("2031-04-05T14:00:00.125+02:00").expect("offset timestamp");

    assert_eq!(
        utc,
        EpochMillis::new(1_933_156_800_125).expect("valid epoch")
    );
    assert_eq!(utc, offset);
    assert_eq!(
        instant::parse_utc("2031-02-30T00:00:00Z"),
        Err(instant::InstantError::Invalid)
    );
    assert_eq!(instant::parse_utc("2031-04-05T12:00:00.1250Z"), Ok(utc));
    for input in [
        "2031-04-05T12:00:00.1251Z",
        "2031-04-05T12:00:00.1250000001Z",
    ] {
        assert_eq!(
            instant::parse_utc(input),
            Err(instant::InstantError::Precision)
        );
    }
    assert_eq!(
        instant::parse_utc("1969-12-31T23:59:59.999Z"),
        Err(instant::InstantError::BeforeEpoch)
    );
    assert_eq!(
        instant::parse_utc(&"x".repeat(256)),
        Err(instant::InstantError::Invalid)
    );
    assert_eq!(
        instant::parse_utc(&"x".repeat(257)),
        Err(instant::InstantError::TooLong)
    );
}
