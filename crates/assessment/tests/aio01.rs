use inventory_assessment::ops::{health_change, instant};
use inventory_core::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};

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
        category: health_change::HealthEventCategory::ScheduledChange,
        status: health_change::HealthEventStatus::Scheduled,
        affected_resources: Some(vec![resource_key()]),
        region: Region::parse("us-west-2").expect("valid region"),
        start: String::from("2031-04-05T12:00:00Z"),
        end: String::from("2031-04-05T13:00:00Z"),
    }
}

#[test]
fn scheduled_health_event_preserves_arn_target_region_and_utc_interval() {
    let parsed = health_change::parse_health_change(valid_event()).expect("valid event");
    let event = parsed.expect("scheduled event retained");

    assert_eq!(event.event_arn, "arn:test:health:e1");
    assert_eq!(
        event.category,
        health_change::HealthEventCategory::ScheduledChange
    );
    assert_eq!(event.status, health_change::HealthEventStatus::Scheduled);
    assert_eq!(event.affected_resources, vec![resource_key()]);
    assert_eq!(
        event.region,
        Region::parse("us-west-2").expect("valid region")
    );
    assert_eq!(
        event.start,
        EpochMillis::new(1_933_156_800_000).expect("valid epoch")
    );
    assert_eq!(
        event.end,
        EpochMillis::new(1_933_160_400_000).expect("valid epoch")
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
fn absent_affected_resource_list_remains_empty() {
    let event = health_change::HealthEventRecord {
        affected_resources: None,
        ..valid_event()
    };

    assert_eq!(
        health_change::parse_health_change(event)
            .expect("valid event")
            .expect("scheduled event")
            .affected_resources,
        Vec::new()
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
fn unrelated_health_category_is_ignored_before_timestamp_parsing() {
    let event = health_change::HealthEventRecord {
        category: health_change::HealthEventCategory::Other,
        start: String::from("not-a-timestamp"),
        ..valid_event()
    };

    assert_eq!(health_change::parse_health_change(event), Ok(None));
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
    assert_eq!(
        instant::parse_utc("2031-04-05T12:00:00.1250Z"),
        Err(instant::InstantError::Precision)
    );
    assert_eq!(
        instant::parse_utc("1969-12-31T23:59:59.999Z"),
        Err(instant::InstantError::BeforeEpoch)
    );
    assert_eq!(
        instant::parse_utc(&"x".repeat(257)),
        Err(instant::InstantError::TooLong)
    );
}
