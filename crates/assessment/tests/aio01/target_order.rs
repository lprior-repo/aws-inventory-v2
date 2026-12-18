use super::{
    CalendarSignalKind, CalendarTarget, HealthEventFixture, build_calendar_entries, health_change,
    health_event_arn, valid_event_fixture,
};

#[test]
fn same_arn_orders_missing_resources_before_explicitly_empty_resources() {
    let event = |affected_resources| {
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", "same-target"),
            source_id: String::from("health:record:shared"),
            affected_resources,
            ..valid_event_fixture()
        }
        .record()
    };
    let inputs = [
        [event(Some(Vec::new())), event(None)],
        [event(None), event(Some(Vec::new()))],
    ];

    for input in inputs {
        let changes = health_change::parse_health_batch(input).expect("valid health events");
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

        assert_eq!(calendar.dated().len(), 2);
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        for entry in calendar.dated() {
            assert_eq!(entry.source_id, "health:record:shared");
            assert_eq!(
                entry.kind,
                CalendarSignalKind::HealthChange {
                    category: health_change::HealthEventCategory::ScheduledChange,
                    status: health_change::HealthEventStatus::Scheduled,
                    delivery: health_change::HealthEventDelivery::default(),
                }
            );
            assert_eq!(
                entry.instant.map(|instant| instant.value()),
                Some(1_933_156_800_000)
            );
            assert_eq!(
                entry.end_instant.map(|instant| instant.value()),
                Some(1_933_160_400_000)
            );
        }

        let event_arn = health_event_arn("us-west-2", "same-target");
        match &calendar.dated()[0].target {
            CalendarTarget::HealthChange {
                event_arn: actual_arn,
                region,
                resources,
            } => {
                assert_eq!(*actual_arn, event_arn.as_str());
                assert_eq!(region.as_str(), "us-west-2");
                assert_eq!(*resources, None);
            }
            _ => assert!(false, "first target should preserve missing resources"),
        }
        match &calendar.dated()[1].target {
            CalendarTarget::HealthChange {
                event_arn: actual_arn,
                region,
                resources,
            } => {
                assert_eq!(*actual_arn, event_arn.as_str());
                assert_eq!(region.as_str(), "us-west-2");
                assert_eq!(*resources, Some([].as_slice()));
            }
            _ => assert!(
                false,
                "second target should preserve explicitly empty resources"
            ),
        }
    }
}

#[test]
fn one_record_preserves_repeated_target_order_through_batch_and_calendar_recovery() {
    let event = |source_id: &str, resource_ids: &[&str]| {
        HealthEventFixture {
            source_id: String::from(source_id),
            status: health_change::HealthEventStatus::Unknown,
            affected_resources: Some(
                resource_ids
                    .iter()
                    .map(|resource_id| super::resource_key_named(resource_id))
                    .collect(),
            ),
            ..valid_event_fixture()
        }
        .record()
    };
    let repeated_record = || [event("health:record:repeated", &["n3", "n1", "n3"])];
    let accepted = health_change::parse_health_batch(repeated_record())
        .expect("one repeated-target record is accepted");

    assert_unknown_change_targets(&accepted, "health:record:repeated", ["n3", "n1", "n3"]);
    let mut calendar = build_calendar_entries(&accepted, &[], &[], &[]).expect("valid calendar");
    assert_unknown_calendar_targets(&calendar, "health:record:repeated", ["n3", "n1", "n3"]);

    let malformed = HealthEventFixture {
        start: String::from("2031-02-30T12:00:00Z"),
        ..valid_event_fixture()
    }
    .record();
    assert_eq!(
        health_change::parse_health_batch([
            event("health:record:repeated", &["n3", "n1", "n3"]),
            malformed,
        ]),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::Start,
        ))
    );
    assert_unknown_calendar_targets(&calendar, "health:record:repeated", ["n3", "n1", "n3"]);

    let recovered =
        health_change::parse_health_batch([event("health:record:recovered", &["n2", "n2", "n2"])])
            .expect("fresh batch recovers after failed replay");
    assert_eq!(recovered.len(), 1);
    calendar
        .replace(&recovered, &[], &[], &[])
        .expect("recovered batch replaces calendar");
    assert_unknown_calendar_targets(&calendar, "health:record:recovered", ["n2", "n2", "n2"]);
}

fn assert_unknown_change_targets(
    changes: &[health_change::ScheduledChange],
    expected_source_id: &str,
    expected_ids: [&str; 3],
) {
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    assert_eq!(change.source_id(), expected_source_id);
    assert_eq!(change.status(), health_change::HealthEventStatus::Unknown);
    assert_eq!(
        change.affected_resources(),
        Some(expected_ids.map(super::resource_key_named).as_slice())
    );
}

fn assert_unknown_calendar_targets(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected_source_id: &str,
    expected_ids: [&str; 3],
) {
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());

    let entry = &calendar.dated()[0];
    assert_eq!(entry.source_id, expected_source_id);
    assert_eq!(
        entry.kind,
        CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Unknown,
            delivery: health_change::HealthEventDelivery::default(),
        }
    );
    assert_eq!(
        entry.instant.map(|instant| instant.value()),
        Some(1_933_156_800_000)
    );
    assert_eq!(
        entry.end_instant.map(|instant| instant.value()),
        Some(1_933_160_400_000)
    );

    let event_arn = health_event_arn(
        "us-west-2",
        "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_1234567890abcdef",
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn: actual_arn,
            region,
            resources,
        } => {
            assert_eq!(*actual_arn, event_arn.as_str());
            assert_eq!(region.as_str(), "us-west-2");
            assert_eq!(
                *resources,
                Some(expected_ids.map(super::resource_key_named).as_slice())
            );
        }
        _ => assert!(false, "calendar changed the repeated health target"),
    }
}
