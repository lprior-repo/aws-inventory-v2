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

use inventory_assessment::ops::{
    health_change, instant,
    maintenance_calendar::{
        CalendarEntry, CalendarSignalKind, CalendarTarget, LifecycleSignal, MAX_CALENDAR_ENTRIES,
        build_calendar_entries,
    },
};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "aio01/batch.rs"]
mod batch;
#[path = "aio01/limits.rs"]
mod limits;
#[path = "aio01/target_capacity.rs"]
mod target_capacity;
#[path = "aio01/target_order.rs"]
mod target_order;
#[path = "aio01/timestamps.rs"]
mod timestamps;

fn resource_key() -> ResourceKey {
    resource_key_named("n1")
}

fn resource_key_named(id: &str) -> ResourceKey {
    resource_key_named_in_region(id, "us-west-2")
}

fn resource_key_named_in_region(id: &str, region: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account id"),
        region: Region::parse(region).expect("valid region"),
        kind: Kind::parse("AWS::Test::Node").expect("valid kind"),
        id: ResourceId::parse(id).expect("valid resource id"),
    }
}

fn health_event_arn(region: &str, event_id: &str) -> String {
    format!("arn:aws:health:{region}::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/{event_id}")
}

fn health_event_arn_with_length(length: usize) -> String {
    const PREFIX: &str = "arn:aws:health:us-west-2::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/AWS_EC2_SYSTEM_MAINTENANCE_EVENT_";
    assert!(length >= PREFIX.len());
    format!("{PREFIX}{}", "a".repeat(length - PREFIX.len()))
}

struct HealthEventFixture {
    event_arn: String,
    source_id: String,
    category: health_change::HealthEventCategory,
    status: health_change::HealthEventStatus,
    delivery: health_change::HealthEventDelivery,
    affected_resources: Option<Vec<ResourceKey>>,
    region: Region,
    start: String,
    end: Option<String>,
}

impl HealthEventFixture {
    fn build(self) -> Result<health_change::HealthEventRecord, health_change::HealthEvidenceError> {
        let mut event =
            health_change::HealthEventRecord::new(health_change::HealthEventRecordInput {
                event_arn: self.event_arn,
                source_id: self.source_id,
                category: self.category,
                status: self.status,
                region: self.region,
                start: self.start,
                end: self.end,
            })?
            .with_delivery(self.delivery);
        if let Some(resources) = self.affected_resources {
            event = event.try_with_affected_resources(resources)?;
        }
        Ok(event)
    }

    fn record(self) -> health_change::HealthEventRecord {
        self.build().expect("valid typed health event fixture")
    }
}

fn valid_event_fixture() -> HealthEventFixture {
    HealthEventFixture {
        event_arn: health_event_arn(
            "us-west-2",
            "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_1234567890abcdef",
        ),
        source_id: String::from("health:record:1"),
        category: health_change::HealthEventCategory::ScheduledChange,
        status: health_change::HealthEventStatus::Scheduled,
        delivery: health_change::HealthEventDelivery::default(),
        affected_resources: Some(vec![resource_key()]),
        region: Region::parse("us-west-2").expect("valid region"),
        start: String::from("2031-04-05T12:00:00Z"),
        end: Some(String::from("2031-04-05T13:00:00Z")),
    }
}

fn valid_event() -> health_change::HealthEventRecord {
    valid_event_fixture().record()
}

fn lifecycle_signal() -> LifecycleSignal<'static> {
    LifecycleSignal::Unknown {
        source_id: "lifecycle:test:1",
        kind: inventory_assessment::ops::calendar::MilestoneKind::Block,
        date: Some(
            inventory_assessment::ops::calendar::parse_date("2031-04-05")
                .expect("valid lifecycle date"),
        ),
        target: Some("runtime:test"),
    }
}

fn parsed_health_events(count: usize) -> Vec<health_change::ScheduledChange> {
    health_change::parse_health_batch((0..count).map(|index| {
        HealthEventFixture {
            source_id: format!("health:aggregate:{index}"),
            affected_resources: None,
            ..valid_event_fixture()
        }
        .record()
    }))
    .expect("valid public health-event batch")
}

fn unrelated_event() -> health_change::HealthEventRecord {
    health_change::HealthEventRecord::new(health_change::HealthEventRecordInput {
        event_arn: String::new(),
        source_id: String::new(),
        category: health_change::HealthEventCategory::Other,
        status: health_change::HealthEventStatus::Unknown,
        region: Region::Global,
        start: String::new(),
        end: None,
    })
    .expect("unrelated evidence does not require scheduled-change fields")
}

#[test]
fn scheduled_health_event_preserves_arn_target_region_and_utc_interval() {
    let parsed = health_change::parse_health_change(valid_event()).expect("valid event");
    let event = parsed.expect("scheduled event retained");

    assert_eq!(
        event.event_arn(),
        health_event_arn(
            "us-west-2",
            "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_1234567890abcdef",
        )
        .as_str()
    );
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
    let malformed = || {
        HealthEventFixture {
            start: String::from("2031-02-30T12:00:00Z"),
            ..valid_event_fixture()
        }
        .record()
    };
    let expected = Err(health_change::HealthEvidenceError::InvalidTimestamp(
        health_change::TimestampField::Start,
    ));

    assert_eq!(
        health_change::parse_health_batch([valid_event()])
            .expect("valid event")
            .len(),
        1
    );
    assert_eq!(
        health_change::parse_health_batch([valid_event(), malformed(), valid_event()]),
        expected
    );

    let recovered = HealthEventFixture {
        source_id: String::from("health:record:recovery"),
        ..valid_event_fixture()
    }
    .record();
    let changes = health_change::parse_health_batch([recovered]).expect("fresh recovery batch");
    let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("recovery calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert_eq!(calendar.dated()[0].source_id, "health:record:recovery");
}

#[test]
fn failed_health_batch_stops_at_malformed_record_and_preserves_prior_result() {
    use std::cell::Cell;

    let prior = health_change::parse_health_batch_report([valid_event()])
        .expect("prior valid health batch");
    let suffix_pulls = Cell::new(0);
    let suffix = std::iter::once_with(|| {
        suffix_pulls.set(suffix_pulls.get() + 1);
        valid_event()
    });
    let malformed = HealthEventFixture {
        start: String::from("2031-02-30T12:00:00Z"),
        ..valid_event_fixture()
    }
    .record();

    let result = health_change::parse_health_batch_report(
        [valid_event(), malformed].into_iter().chain(suffix),
    );

    assert_eq!(
        result,
        Err(health_change::HealthBatchError {
            record_index: 1,
            stage: health_change::HealthBatchStage::Timestamp,
            source: health_change::HealthEvidenceError::InvalidTimestamp(
                health_change::TimestampField::Start,
            ),
        })
    );
    assert_eq!(suffix_pulls.get(), 0);
    let retained = prior.first().expect("prior result remains retained");
    assert_eq!(retained.event_arn(), valid_event_fixture().event_arn);
    assert_eq!(retained.source_id(), "health:record:1");
    assert_eq!(retained.start().value(), 1_933_156_800_000);
    assert_eq!(
        retained.end().map(EpochMillis::value),
        Some(1_933_160_400_000)
    );
}

#[test]
fn invalid_end_timestamp_after_success_is_rejected_with_end_field() {
    let valid = health_change::parse_health_change(valid_event());
    assert!(valid.is_ok());
    let invalid = HealthEventFixture {
        end: Some(String::from("2031-02-30T13:00:00Z")),
        ..valid_event_fixture()
    }
    .record();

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
        let event = HealthEventFixture {
            start: String::from(start),
            end: Some(String::from(end)),
            ..valid_event_fixture()
        }
        .record();
        match (health_change::parse_health_change(event), expected) {
            (Ok(Some(present_event)), Ok((matched_start, matched_end))) => {
                assert_eq!(present_event.start().value(), matched_start);
                assert_eq!(
                    present_event.end().map(EpochMillis::value),
                    Some(matched_end)
                );
            }
            (Err(error), Err(expected_error)) => assert_eq!(error, expected_error),
            _ => assert!(false, "interval result did not match its expected outcome"),
        }
    }
}

#[test]
fn direct_scheduled_change_interval_uses_inclusive_millisecond_bounds() {
    let arn = health_event_arn("us-west-2", "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_interval");
    let region = Region::parse("us-west-2").expect("valid region");
    let direct = |start, end| {
        health_change::ScheduledChange::new(health_change::ScheduledChangeInput {
            event_arn: arn.clone(),
            source_id: String::from("health:record:direct-interval"),
            status: health_change::HealthEventStatus::Scheduled,
            affected_resources: None,
            region: region.clone(),
            start,
            end,
        })
    };
    let start = EpochMillis::new(1_933_156_800_000).expect("valid start");
    let adjacent = EpochMillis::new(1_933_156_800_001).expect("adjacent millisecond");

    let equal = direct(start, Some(start)).expect("equal bounds are accepted");
    assert_eq!(equal.start(), start);
    assert_eq!(equal.end(), Some(start));

    let one_millisecond = direct(start, Some(adjacent)).expect("adjacent bounds are accepted");
    assert_eq!(one_millisecond.start(), start);
    assert_eq!(one_millisecond.end(), Some(adjacent));

    assert_eq!(
        direct(adjacent, Some(start)),
        Err(health_change::HealthEvidenceError::ReversedInterval)
    );
}

#[test]
fn same_day_calendar_orders_precise_instants_before_source() {
    let cases = [
        (
            HealthEventFixture {
                source_id: String::from("health:record:a-later"),
                start: String::from("2031-04-05T13:00:00Z"),
                end: Some(String::from("2031-04-05T14:00:00Z")),
                ..valid_event_fixture()
            }
            .record(),
            HealthEventFixture {
                source_id: String::from("health:record:z-earlier"),
                start: String::from("2031-04-05T12:00:00Z"),
                end: Some(String::from("2031-04-05T13:00:00Z")),
                ..valid_event_fixture()
            }
            .record(),
            [
                (
                    "health:record:z-earlier",
                    1_933_156_800_000,
                    1_933_160_400_000,
                ),
                (
                    "health:record:a-later",
                    1_933_160_400_000,
                    1_933_164_000_000,
                ),
            ],
        ),
        (
            HealthEventFixture {
                source_id: String::from("health:record:a-earlier"),
                start: String::from("2031-04-05T12:00:00Z"),
                end: Some(String::from("2031-04-05T13:00:00Z")),
                ..valid_event_fixture()
            }
            .record(),
            HealthEventFixture {
                source_id: String::from("health:record:z-later"),
                start: String::from("2031-04-05T13:00:00Z"),
                end: Some(String::from("2031-04-05T14:00:00Z")),
                ..valid_event_fixture()
            }
            .record(),
            [
                (
                    "health:record:a-earlier",
                    1_933_156_800_000,
                    1_933_160_400_000,
                ),
                (
                    "health:record:z-later",
                    1_933_160_400_000,
                    1_933_164_000_000,
                ),
            ],
        ),
    ];
    let expected_date =
        inventory_assessment::ops::calendar::parse_date("2031-04-05").expect("valid expected date");

    for (first, second, expected) in cases {
        let changes = health_change::parse_health_batch([first, second]).expect("valid batch");
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

        assert_eq!(calendar.dated().len(), 2);
        assert!(calendar.undated().is_empty());
        for (entry, (source_id, start, end)) in calendar.dated().iter().zip(expected) {
            assert_eq!(entry.date, expected_date);
            assert_eq!(entry.source_id, source_id);
            assert_eq!(entry.instant.map(EpochMillis::value), Some(start));
            assert_eq!(entry.end_instant.map(EpochMillis::value), Some(end));
        }
    }
}

#[test]
fn same_day_calendar_orders_matching_sources_by_instant_before_health_target() {
    let lower_target_arn = health_event_arn("us-west-2", "a-target");
    let higher_target_arn = health_event_arn("us-west-2", "z-target");
    let later_lower_target = HealthEventFixture {
        event_arn: lower_target_arn.clone(),
        source_id: String::from("health:record:shared"),
        start: String::from("2031-04-05T13:00:00Z"),
        end: Some(String::from("2031-04-05T14:00:00Z")),
        ..valid_event_fixture()
    }
    .record();
    let earlier_higher_target = HealthEventFixture {
        event_arn: higher_target_arn.clone(),
        source_id: String::from("health:record:shared"),
        start: String::from("2031-04-05T12:00:00Z"),
        end: Some(String::from("2031-04-05T13:00:00Z")),
        ..valid_event_fixture()
    }
    .record();
    let changes = health_change::parse_health_batch([earlier_higher_target, later_lower_target])
        .expect("matching source identifiers are accepted");
    let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

    assert_eq!(calendar.dated().len(), 2);
    let first = calendar.dated().first().expect("first dated entry");
    let second = calendar.dated().get(1).expect("second dated entry");
    assert_eq!(first.source_id, "health:record:shared");
    assert_eq!(second.source_id, first.source_id);
    assert_eq!(
        first.instant.map(EpochMillis::value),
        Some(1_933_156_800_000)
    );
    assert_eq!(
        second.instant.map(EpochMillis::value),
        Some(1_933_160_400_000)
    );
    match &first.target {
        CalendarTarget::HealthChange { event_arn, .. } => {
            assert_eq!(*event_arn, higher_target_arn.as_str());
        }
        _ => assert!(false, "first calendar target is not Health"),
    }
    match &second.target {
        CalendarTarget::HealthChange { event_arn, .. } => {
            assert_eq!(*event_arn, lower_target_arn.as_str());
        }
        _ => assert!(false, "second calendar target is not Health"),
    }
}

#[test]
fn same_day_same_source_orders_health_status_before_arn_independent_of_input() {
    let event = |event_id: &str, status| {
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", event_id),
            source_id: String::from("health:record:shared"),
            status,
            start: String::from("2031-04-05T12:00:00Z"),
            end: Some(String::from("2031-04-05T13:00:00Z")),
            ..valid_event_fixture()
        }
        .record()
    };
    let events = || {
        [
            event("z-target", health_change::HealthEventStatus::Scheduled),
            event("a-target", health_change::HealthEventStatus::Ongoing),
            event("m-target", health_change::HealthEventStatus::Scheduled),
        ]
    };
    let forward = events();
    let reversed = {
        let mut input = events();
        input.reverse();
        input
    };
    let expected_date =
        inventory_assessment::ops::calendar::parse_date("2031-04-05").expect("valid date");
    let expected = [
        (health_change::HealthEventStatus::Scheduled, "m-target"),
        (health_change::HealthEventStatus::Scheduled, "z-target"),
        (health_change::HealthEventStatus::Ongoing, "a-target"),
    ];

    for input in [forward, reversed] {
        let changes = health_change::parse_health_batch(input).expect("valid health events");
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

        assert_eq!(calendar.dated().len(), expected.len());
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        for (entry, (expected_status, event_id)) in calendar.dated().iter().zip(expected) {
            assert_eq!(entry.date, expected_date);
            assert_eq!(entry.source_id, "health:record:shared");
            assert_eq!(
                entry.kind,
                CalendarSignalKind::HealthChange {
                    category: health_change::HealthEventCategory::ScheduledChange,
                    status: expected_status,
                    delivery: health_change::HealthEventDelivery::default(),
                }
            );
            match &entry.target {
                CalendarTarget::HealthChange { event_arn, .. } => {
                    assert_eq!(*event_arn, health_event_arn("us-west-2", event_id).as_str());
                }
                _ => assert!(false, "calendar changed the Health target"),
            }
        }
    }
}

#[test]
fn calendar_preserves_raw_health_status_codes_including_open_before_start() {
    let statuses = [
        health_change::HealthStatusCode::Open,
        health_change::HealthStatusCode::Upcoming,
        health_change::HealthStatusCode::Closed,
    ];

    for status_code in statuses {
        let event = HealthEventFixture {
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery {
                status_code: Some(status_code),
                page: None,
            },
            start: String::from("2031-04-05T12:00:00Z"),
            ..valid_event_fixture()
        }
        .record();
        let changes = health_change::parse_health_batch([event]).expect("valid raw status event");
        assert_eq!(changes[0].delivery().status_code, Some(status_code));
        assert_eq!(
            changes[0].status(),
            health_change::HealthEventStatus::Scheduled
        );
        if status_code == health_change::HealthStatusCode::Open {
            assert!(changes[0].start().value() > 1_787_836_743_000);
        }
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

        assert_eq!(calendar.dated().len(), 1);
        assert!(calendar.undated().is_empty());
        let entry = &calendar.dated()[0];
        assert_eq!(
            entry.date,
            inventory_assessment::ops::calendar::parse_date("2031-04-05")
                .expect("valid expected date")
        );
        assert_eq!(
            entry.kind,
            CalendarSignalKind::HealthChange {
                category: health_change::HealthEventCategory::ScheduledChange,
                status: health_change::HealthEventStatus::Scheduled,
                delivery: health_change::HealthEventDelivery {
                    status_code: Some(status_code),
                    page: None,
                },
            }
        );
    }
}

#[test]
fn same_day_same_source_orders_delivery_before_arn_independent_of_input() {
    let event = |event_id: &str, status_code| {
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", event_id),
            source_id: String::from("health:record:delivery-order"),
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery {
                status_code: Some(status_code),
                page: None,
            },
            start: String::from("2031-04-05T12:00:00Z"),
            ..valid_event_fixture()
        }
        .record()
    };
    let events = || {
        [
            event("a-target", health_change::HealthStatusCode::Closed),
            event("z-target", health_change::HealthStatusCode::Open),
        ]
    };
    let forward = events();
    let reversed = {
        let mut input = events();
        input.reverse();
        input
    };
    let expected = [
        (health_change::HealthStatusCode::Open, "z-target"),
        (health_change::HealthStatusCode::Closed, "a-target"),
    ];

    for input in [forward, reversed] {
        let changes = health_change::parse_health_batch(input).expect("valid health events");
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");
        assert_eq!(calendar.dated().len(), expected.len());

        for (entry, (status_code, event_id)) in calendar.dated().iter().zip(expected) {
            assert_eq!(entry.source_id, "health:record:delivery-order");
            assert_eq!(
                entry.kind,
                CalendarSignalKind::HealthChange {
                    category: health_change::HealthEventCategory::ScheduledChange,
                    status: health_change::HealthEventStatus::Scheduled,
                    delivery: health_change::HealthEventDelivery {
                        status_code: Some(status_code),
                        page: None,
                    },
                }
            );
            match &entry.target {
                CalendarTarget::HealthChange { event_arn, .. } => {
                    assert_eq!(*event_arn, health_event_arn("us-west-2", event_id).as_str());
                }
                _ => assert!(false, "calendar changed the Health target"),
            }
        }
    }
}

fn assert_open_health_pages_in_calendar(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    expected: [(health_change::HealthEventPage, &str); 3],
) {
    assert_eq!(calendar.dated().len(), expected.len());
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let expected_date =
        inventory_assessment::ops::calendar::parse_date("2031-04-05").expect("valid date");

    for (entry, (page, event_id)) in calendar.dated().iter().zip(expected) {
        assert_eq!(entry.date, expected_date);
        assert_eq!(entry.source_id, "health:record:paged");
        assert_eq!(
            entry.instant.map(EpochMillis::value),
            Some(1_933_156_800_000)
        );
        assert_eq!(
            entry.end_instant.map(EpochMillis::value),
            Some(1_933_160_400_000)
        );
        assert_eq!(
            entry.kind,
            CalendarSignalKind::HealthChange {
                category: health_change::HealthEventCategory::ScheduledChange,
                status: health_change::HealthEventStatus::Scheduled,
                delivery: health_change::HealthEventDelivery {
                    status_code: Some(health_change::HealthStatusCode::Open),
                    page: Some(page),
                },
            }
        );
        let expected_arn = health_event_arn("us-west-2", event_id);
        let expected_resources = [resource_key_named(event_id)];
        match &entry.target {
            CalendarTarget::HealthChange {
                event_arn,
                region,
                resources,
            } => {
                assert_eq!(*event_arn, expected_arn.as_str());
                assert_eq!(region.as_str(), "us-west-2");
                assert_eq!(*resources, Some(expected_resources.as_slice()));
            }
            _ => assert!(false, "calendar changed the paged Health target"),
        }
    }
}

#[test]
fn same_status_open_pages_are_jointly_ordered_and_lossless_in_calendar() {
    let page_events = [
        (
            health_change::HealthEventPage::new(1, 1).expect("valid complete page"),
            "z-page-1-of-1",
        ),
        (
            health_change::HealthEventPage::new(1, 10).expect("valid first partial page"),
            "m-page-1-of-10",
        ),
        (
            health_change::HealthEventPage::new(2, 2).expect("valid final partial page"),
            "a-page-2-of-2",
        ),
    ];
    let event = |event_id: &str, page| {
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", event_id),
            source_id: String::from("health:record:paged"),
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery {
                status_code: Some(health_change::HealthStatusCode::Open),
                page: Some(page),
            },
            affected_resources: Some(vec![resource_key_named(event_id)]),
            ..valid_event_fixture()
        }
        .record()
    };
    let forward = page_events
        .iter()
        .map(|&(page, event_id)| event(event_id, page))
        .collect::<Vec<_>>();
    let reversed = page_events
        .iter()
        .rev()
        .map(|&(page, event_id)| event(event_id, page))
        .collect::<Vec<_>>();

    for records in [forward, reversed] {
        let changes = health_change::parse_health_batch(records).expect("valid page batch");
        let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");
        assert_open_health_pages_in_calendar(&calendar, page_events);
    }
}

#[test]
fn calendar_replay_replaces_stale_health_evidence() {
    let stale = HealthEventFixture {
        source_id: String::from("health:record:stale"),
        ..valid_event_fixture()
    }
    .record();
    let stale_changes = health_change::parse_health_batch([stale]).expect("valid initial batch");
    let mut calendar =
        build_calendar_entries(&stale_changes, &[], &[], &[]).expect("initial calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(calendar.dated()[0].source_id, "health:record:stale");

    let replacement = HealthEventFixture {
        event_arn: health_event_arn("us-east-1", "fresh-replay"),
        source_id: String::from("health:record:fresh-replay"),
        region: Region::parse("us-east-1").expect("valid region"),
        affected_resources: Some(vec![resource_key_named_in_region("fresh", "us-east-1")]),
        start: String::from("2031-04-06T09:00:00Z"),
        end: Some(String::from("2031-04-06T10:00:00Z")),
        ..valid_event_fixture()
    }
    .record();
    let replacement_changes =
        health_change::parse_health_batch([replacement]).expect("valid replacement batch");
    calendar
        .replace(&replacement_changes, &[], &[], &[])
        .expect("replacement calendar");

    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = &calendar.dated()[0];
    assert_eq!(entry.source_id, "health:record:fresh-replay");
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_933_232_400_000)
    );
    assert_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_933_236_000_000)
    );
    assert!(
        !calendar
            .dated()
            .iter()
            .any(|item_entry| item_entry.source_id == "health:record:stale")
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn,
            region,
            resources,
        } => {
            assert_eq!(
                *event_arn,
                health_event_arn("us-east-1", "fresh-replay").as_str()
            );
            assert_eq!(region.as_str(), "us-east-1");
            assert_eq!(
                *resources,
                Some([resource_key_named_in_region("fresh", "us-east-1")].as_slice())
            );
        }
        _ => assert!(false, "calendar retained a non-Health replacement"),
    }
}

#[test]
fn calendar_normalizes_cross_midnight_offset_instants_and_preserves_identity_on_replay() {
    let event = || {
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", "cross-midnight-replay"),
            source_id: String::from("health:record:cross-midnight-replay"),
            start: String::from("2031-04-05T23:30:00-02:00"),
            end: Some(String::from("2031-04-06T03:00:00+01:00")),
            ..valid_event_fixture()
        }
        .record()
    };
    let expected_date =
        inventory_assessment::ops::calendar::parse_date("2031-04-06").expect("valid UTC date");
    let expected_arn = health_event_arn("us-west-2", "cross-midnight-replay");
    let changes = health_change::parse_health_batch([event()]).expect("valid offset event");
    let mut calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("valid calendar");

    for entry in calendar.dated() {
        assert_eq!(entry.date, expected_date);
        assert_eq!(entry.source_id, "health:record:cross-midnight-replay");
        assert_eq!(
            entry.instant.map(EpochMillis::value),
            Some(1_933_205_400_000)
        );
        assert_eq!(
            entry.end_instant.map(EpochMillis::value),
            Some(1_933_207_200_000)
        );
        match &entry.target {
            CalendarTarget::HealthChange { event_arn, .. } => {
                assert_eq!(*event_arn, expected_arn);
            }
            _ => assert!(false, "calendar changed the scheduled-health identity"),
        }
    }
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());

    let replay = health_change::parse_health_batch([event()]).expect("valid replay event");
    calendar
        .replace(&replay, &[], &[], &[])
        .expect("replayed calendar");

    for entry in calendar.dated() {
        assert_eq!(entry.date, expected_date);
        assert_eq!(entry.source_id, "health:record:cross-midnight-replay");
        assert_eq!(
            entry.instant.map(EpochMillis::value),
            Some(1_933_205_400_000)
        );
        assert_eq!(
            entry.end_instant.map(EpochMillis::value),
            Some(1_933_207_200_000)
        );
        match &entry.target {
            CalendarTarget::HealthChange { event_arn, .. } => {
                assert_eq!(*event_arn, expected_arn);
            }
            _ => assert!(
                false,
                "calendar changed the scheduled-health identity on replay"
            ),
        }
    }
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
}

#[test]
fn parsed_health_event_flows_through_calendar_consumer() -> Result<(), String> {
    let ongoing = || {
        HealthEventFixture {
            status: health_change::HealthEventStatus::Ongoing,
            affected_resources: Some(vec![resource_key(), resource_key_named("n2")]),
            ..valid_event_fixture()
        }
        .record()
    };
    let changes =
        health_change::parse_health_batch([ongoing()]).map_err(|error| format!("{error:?}"))?;
    check_eq!(changes.len(), 1);
    check_eq!(
        changes[0].status(),
        health_change::HealthEventStatus::Ongoing
    );
    let calendar =
        build_calendar_entries(&changes, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;
    let replay =
        health_change::parse_health_batch([ongoing()]).map_err(|error| format!("{error:?}"))?;
    let replay_calendar =
        build_calendar_entries(&replay, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;
    check_eq!(&calendar, &replay_calendar);

    check_eq!(calendar.dated().len(), 1);
    check!(calendar.undated().is_empty());
    let entry = match calendar.dated().first() {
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
            delivery: health_change::HealthEventDelivery::default(),
        }
    );
    let expected_resources = [resource_key(), resource_key_named("n2")];
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn,
            region,
            resources,
        } => {
            check_eq!(
                *event_arn,
                health_event_arn(
                    "us-west-2",
                    "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_1234567890abcdef",
                )
                .as_str()
            );
            check_eq!(region.as_str(), "us-west-2");
            check_eq!(*resources, Some(expected_resources.as_slice()));
        }
        _ => return Err(String::from("calendar changed parsed health target")),
    }

    let repeated_changes =
        health_change::parse_health_batch([ongoing()]).map_err(|error| format!("{error:?}"))?;
    let repeated_calendar = build_calendar_entries(&repeated_changes, &[], &[], &[])
        .map_err(|error| format!("{error:?}"))?;
    check_eq!(repeated_calendar.dated(), calendar.dated());
    check_eq!(repeated_calendar.undated(), calendar.undated());
    let another = HealthEventFixture {
        source_id: String::from("health:record:2"),
        ..HealthEventFixture {
            status: health_change::HealthEventStatus::Ongoing,
            affected_resources: Some(vec![resource_key(), resource_key_named("n2")]),
            ..valid_event_fixture()
        }
    }
    .record();
    let next =
        health_change::parse_health_batch([another]).map_err(|error| format!("{error:?}"))?;
    let distinct =
        build_calendar_entries(&next, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;
    let distinct_entry = distinct
        .dated()
        .first()
        .ok_or_else(|| String::from("calendar omitted distinct accepted event"))?;
    check_eq!(distinct_entry.source_id, "health:record:2");
    check_eq!(distinct_entry.target, entry.target);

    let recovery_later = || {
        HealthEventFixture {
            event_arn: health_event_arn(
                "us-east-1",
                "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_recovery_later",
            ),
            source_id: String::from("health:record:a-later"),
            status: health_change::HealthEventStatus::Scheduled,
            affected_resources: Some(vec![resource_key_named_in_region("n3", "us-east-1")]),
            region: Region::parse("us-east-1").expect("valid region"),
            start: String::from("2031-04-06T09:00:00Z"),
            end: Some(String::from("2031-04-06T10:00:00Z")),
            ..valid_event_fixture()
        }
        .record()
    };
    let recovery_earlier = || {
        HealthEventFixture {
            event_arn: health_event_arn(
                "eu-west-1",
                "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_recovery_earlier",
            ),
            source_id: String::from("health:record:z-earlier"),
            status: health_change::HealthEventStatus::Scheduled,
            affected_resources: Some(vec![resource_key_named_in_region("n4", "eu-west-1")]),
            region: Region::parse("eu-west-1").expect("valid region"),
            start: String::from("2031-04-05T10:00:00Z"),
            end: Some(String::from("2031-04-05T11:00:00Z")),
            ..valid_event_fixture()
        }
        .record()
    };
    let invalid = HealthEventFixture {
        end: Some(String::from("2031-02-30T13:00:00Z")),
        ..valid_event_fixture()
    }
    .record();
    check_eq!(
        health_change::parse_health_batch([recovery_later(), invalid, recovery_earlier()]),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::End
        ))
    );

    let invalid_start = HealthEventFixture {
        start: String::from("2031-02-30T12:00:00Z"),
        ..valid_event_fixture()
    }
    .record();
    check_eq!(
        health_change::parse_health_batch([invalid_start]),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::Start
        ))
    );

    let recovered = health_change::parse_health_batch([recovery_later(), recovery_earlier()])
        .map_err(|error| format!("{error:?}"))?;
    check!(
        recovered
            .iter()
            .map(health_change::ScheduledChange::source_id)
            .eq(["health:record:a-later", "health:record:z-earlier"])
    );
    let reversed = health_change::parse_health_batch([recovery_earlier(), recovery_later()])
        .map_err(|error| format!("{error:?}"))?;
    check!(reversed.iter().eq(recovered.iter().rev()));
    let recovered_calendar =
        build_calendar_entries(&recovered, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;
    let reversed_calendar =
        build_calendar_entries(&reversed, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;

    let earlier_region = Region::parse("eu-west-1").expect("valid expected region");
    let later_region = Region::parse("us-east-1").expect("valid expected region");
    let earlier_resources = [resource_key_named_in_region("n4", "eu-west-1")];
    let later_resources = [resource_key_named_in_region("n3", "us-east-1")];
    let expected = [
        CalendarEntry {
            date: inventory_assessment::ops::calendar::parse_date("2031-04-05")
                .expect("valid expected date"),
            instant: Some(EpochMillis::new(1_933_149_600_000).expect("valid expected instant")),
            end_instant: Some(
                EpochMillis::new(1_933_153_200_000).expect("valid expected end instant"),
            ),
            kind: CalendarSignalKind::HealthChange {
                category: health_change::HealthEventCategory::ScheduledChange,
                status: health_change::HealthEventStatus::Scheduled,
                delivery: health_change::HealthEventDelivery::default(),
            },
            source_id: "health:record:z-earlier",
            target: CalendarTarget::HealthChange {
                event_arn: "arn:aws:health:eu-west-1::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/AWS_EC2_SYSTEM_MAINTENANCE_EVENT_recovery_earlier",
                region: &earlier_region,
                resources: Some(earlier_resources.as_slice()),
            },
        },
        CalendarEntry {
            date: inventory_assessment::ops::calendar::parse_date("2031-04-06")
                .expect("valid expected date"),
            instant: Some(EpochMillis::new(1_933_232_400_000).expect("valid expected instant")),
            end_instant: Some(
                EpochMillis::new(1_933_236_000_000).expect("valid expected end instant"),
            ),
            kind: CalendarSignalKind::HealthChange {
                category: health_change::HealthEventCategory::ScheduledChange,
                status: health_change::HealthEventStatus::Scheduled,
                delivery: health_change::HealthEventDelivery::default(),
            },
            source_id: "health:record:a-later",
            target: CalendarTarget::HealthChange {
                event_arn: "arn:aws:health:us-east-1::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/AWS_EC2_SYSTEM_MAINTENANCE_EVENT_recovery_later",
                region: &later_region,
                resources: Some(later_resources.as_slice()),
            },
        },
    ];
    for current_calendar in [&recovered_calendar, &reversed_calendar] {
        check_eq!(current_calendar.dated(), expected.as_slice());
        check!(current_calendar.undated().is_empty());
        check!(current_calendar.rejected().is_empty());
    }
    for source_id in [String::new(), "x".repeat(4097)] {
        check_eq!(
            HealthEventFixture {
                source_id,
                start: String::from("2031-02-30T12:00:00Z"),
                ..valid_event_fixture()
            }
            .build(),
            Err(health_change::HealthEvidenceError::InvalidSource)
        );
    }
    Ok(())
}

#[test]
fn documented_single_component_arn_rejects_malformed_neighbors_and_reaches_calendar() {
    const EVENT_ARN: &str =
        "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_90353408594353983";
    let invalid_event_arns = [
        "arn:aws:ec2:us-east-1::event/EC2/TYPE/ID",
        "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_90353408594353983/EXTRA",
        "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_90353408594353983/",
        "arn:aws:health:us-east-1::event//",
    ];

    for event_arn in invalid_event_arns {
        assert_eq!(
            HealthEventFixture {
                event_arn: String::from(event_arn),
                ..valid_event_fixture()
            }
            .build(),
            Err(health_change::HealthEvidenceError::InvalidEventArn)
        );
    }

    let source_id = "health:record:documented-retirement";
    let resources = [resource_key_named_in_region(
        "i-1234567890abcdef0",
        "us-east-1",
    )];
    let event = HealthEventFixture {
        event_arn: String::from(EVENT_ARN),
        source_id: String::from(source_id),
        delivery: health_change::HealthEventDelivery {
            status_code: Some(health_change::HealthStatusCode::Open),
            page: None,
        },
        affected_resources: Some(resources.to_vec()),
        region: Region::parse("us-east-1").expect("valid region"),
        start: String::from("2026-08-27T13:19:03Z"),
        end: Some(String::from("2026-08-27T14:19:03Z")),
        ..valid_event_fixture()
    }
    .record();
    let change = health_change::parse_health_change(event)
        .expect("documented AWS Health event is valid")
        .expect("scheduled change is retained");

    assert_eq!(change.event_arn(), EVENT_ARN);
    assert_eq!(change.source_id(), source_id);
    assert_eq!(
        change.delivery().status_code,
        Some(health_change::HealthStatusCode::Open)
    );
    assert_eq!(change.affected_resources(), Some(resources.as_slice()));
    assert_eq!(change.start().value(), 1_787_836_743_000);
    assert_eq!(
        change.end().map(EpochMillis::value),
        Some(1_787_840_343_000)
    );

    let changes = [change];
    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("documented AWS Health event reaches calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = &calendar.dated()[0];
    assert_eq!(
        entry.kind,
        CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery {
                status_code: Some(health_change::HealthStatusCode::Open),
                page: None,
            },
        }
    );
    assert_eq!(
        entry.date,
        inventory_assessment::ops::calendar::parse_date("2026-08-27").expect("valid expected date")
    );
    assert_eq!(entry.source_id, source_id);
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_787_836_743_000)
    );
    assert_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_787_840_343_000)
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn,
            region,
            resources: calendar_resources,
        } => {
            assert_eq!(*event_arn, EVENT_ARN);
            assert_eq!(region.as_str(), "us-east-1");
            assert_eq!(*calendar_resources, Some(resources.as_slice()));
        }
        _ => assert!(false, "calendar changed the documented AWS Health origin"),
    }
}

#[test]
fn scheduled_health_event_without_end_reaches_calendar() -> Result<(), String> {
    let input = HealthEventFixture {
        end: None,
        ..valid_event_fixture()
    }
    .record();
    let event = match health_change::parse_health_change(input) {
        Ok(Some(event)) => event,
        Ok(None) => return Err(String::from("scheduled health event was ignored")),
        Err(error) => return Err(format!("scheduled health event rejected: {error:?}")),
    };
    check_eq!(event.start().value(), 1_933_156_800_000);
    check_eq!(event.end(), None);

    let changes = [event];
    let calendar =
        build_calendar_entries(&changes, &[], &[], &[]).map_err(|error| format!("{error:?}"))?;
    check_eq!(calendar.dated().len(), 1);
    check!(calendar.undated().is_empty());
    let entry = match calendar.dated().first() {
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
            check_eq!(
                *event_arn,
                health_event_arn(
                    "us-west-2",
                    "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_1234567890abcdef",
                )
                .as_str()
            );
        }
        _ => return Err(String::from("calendar changed parsed health target")),
    }
    Ok(())
}

#[test]
fn health_calendar_preserves_missing_and_explicitly_empty_targets() -> Result<(), String> {
    for (affected_resources, expected_count) in [(None, None), (Some(Vec::new()), Some(0))] {
        let input = HealthEventFixture {
            affected_resources,
            ..valid_event_fixture()
        }
        .record();
        let event = match health_change::parse_health_change(input) {
            Ok(Some(event)) => event,
            Ok(None) => return Err(String::from("scheduled health event was ignored")),
            Err(error) => return Err(format!("scheduled health event rejected: {error:?}")),
        };
        let changes = [event];
        let calendar = build_calendar_entries(&changes, &[], &[], &[])
            .map_err(|error| format!("{error:?}"))?;
        let entry = match calendar.dated().first() {
            Some(entry) => entry,
            None => return Err(String::from("calendar omitted parsed health event")),
        };
        match &entry.target {
            CalendarTarget::HealthChange { resources, .. } => {
                check_eq!(
                    resources.map(|item_resources| item_resources.len()),
                    expected_count
                );
            }
            _ => return Err(String::from("calendar changed parsed health target")),
        }
    }
    Ok(())
}

#[test]
fn absent_affected_resource_list_remains_unknown() {
    let event = HealthEventFixture {
        affected_resources: None,
        ..valid_event_fixture()
    }
    .record();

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
    let event = HealthEventFixture {
        affected_resources: Some(Vec::new()),
        ..valid_event_fixture()
    }
    .record();

    assert_eq!(
        health_change::parse_health_change(event)
            .expect("valid event")
            .expect("scheduled event")
            .affected_resources(),
        Some([].as_slice())
    );
}

#[test]
fn empty_scheduled_event_identity_is_rejected_before_invalid_source() {
    for source_id in [String::from("health:record:1"), String::new()] {
        let event = HealthEventFixture {
            event_arn: String::new(),
            source_id,
            ..valid_event_fixture()
        };

        assert_eq!(
            event.build(),
            Err(health_change::HealthEvidenceError::EmptyEventArn)
        );
    }
}

#[test]
fn oversized_scheduled_event_identity_is_rejected() {
    let event = HealthEventFixture {
        event_arn: health_event_arn_with_length(health_change::MAX_EVENT_ARN_BYTES + 1),
        ..valid_event_fixture()
    };

    assert_eq!(
        event.build(),
        Err(health_change::HealthEvidenceError::EventArnTooLong)
    );
}

#[test]
fn maximum_length_aws_health_event_arn_is_retained() {
    let event_arn = health_event_arn_with_length(health_change::MAX_EVENT_ARN_BYTES);
    let parsed = health_change::parse_health_change(
        HealthEventFixture {
            event_arn: event_arn.clone(),
            ..valid_event_fixture()
        }
        .record(),
    )
    .expect("maximum-length valid AWS Health ARN accepted")
    .expect("scheduled event retained");

    assert_eq!(parsed.event_arn(), event_arn);
}

#[test]
fn utf8_source_id_at_and_above_byte_limit_is_checked_through_calendar() {
    let source_id = String::from("é")
        .repeat(inventory_assessment::ops::calendar::MAX_SOURCE_ID_BYTES / "é".len());
    assert_eq!(
        source_id.len(),
        inventory_assessment::ops::calendar::MAX_SOURCE_ID_BYTES
    );
    let event = HealthEventFixture {
        source_id,
        affected_resources: None,
        ..valid_event_fixture()
    }
    .record();
    let changes = health_change::parse_health_batch([event]).expect("maximum-byte source accepted");
    let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("calendar built");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar
        .dated()
        .first()
        .expect("source retained in calendar");
    assert_eq!(
        entry.source_id.len(),
        inventory_assessment::ops::calendar::MAX_SOURCE_ID_BYTES
    );
    assert!(
        entry
            .source_id
            .as_bytes()
            .chunks_exact("é".len())
            .all(|bytes| bytes == "é".as_bytes())
    );
    assert_eq!(
        entry.date,
        inventory_assessment::ops::calendar::parse_date("2031-04-05").expect("valid expected date")
    );
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_933_156_800_000)
    );
    assert_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_933_160_400_000)
    );

    let mut oversized_source = String::from("é")
        .repeat(inventory_assessment::ops::calendar::MAX_SOURCE_ID_BYTES / "é".len());
    oversized_source.push('x');
    assert_eq!(
        oversized_source.len(),
        inventory_assessment::ops::calendar::MAX_SOURCE_ID_BYTES + 1
    );
    assert_eq!(
        HealthEventFixture {
            source_id: oversized_source,
            ..valid_event_fixture()
        }
        .build(),
        Err(health_change::HealthEvidenceError::InvalidSource)
    );
}

fn assert_aws_health_arn_reaches_calendar(event_arn: &str, region: Region, arn_region: &str) {
    let source_id = "health:record:arn-witness";
    let event = HealthEventFixture {
        event_arn: String::from(event_arn),
        source_id: String::from(source_id),
        affected_resources: None,
        region,
        start: String::from("2026-08-27T13:19:03Z"),
        end: Some(String::from("2026-08-27T14:19:03Z")),
        ..valid_event_fixture()
    }
    .record();
    let change = health_change::parse_health_change(event)
        .expect("supported AWS Health ARN accepted")
        .expect("scheduled event retained");
    let changes = [change];
    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("supported AWS Health event reaches calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar.dated().first().expect("calendar retained event");
    assert_eq!(
        entry.date,
        inventory_assessment::ops::calendar::parse_date("2026-08-27").expect("valid expected date")
    );
    assert_eq!(entry.source_id, source_id);
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_787_836_743_000)
    );
    assert_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_787_840_343_000)
    );
    assert_eq!(
        entry.kind,
        CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery::default(),
        }
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn: actual_arn,
            region: actual_region,
            resources,
        } => {
            assert_eq!(*actual_arn, event_arn);
            assert_eq!(actual_region.as_str(), arn_region);
            assert_eq!(*resources, None);
        }
        _ => assert!(false, "calendar changed the AWS Health origin"),
    }
}

#[test]
fn lambda_page_delivery_preserves_partial_targets_and_rejects_invalid_pages() {
    let page_one_of_ten =
        health_change::HealthEventPage::new(1, 10).expect("valid first page of a partial response");
    let page_one_of_one =
        health_change::HealthEventPage::new(1, 1).expect("valid page of a complete response");
    assert_eq!(page_one_of_ten.number(), 1);
    assert_eq!(page_one_of_ten.total(), 10);
    assert!(page_one_of_ten.is_partial());
    assert_eq!(page_one_of_one.number(), 1);
    assert_eq!(page_one_of_one.total(), 1);
    assert!(!page_one_of_one.is_partial());
    for (page, total) in [(0, 10), (1, 0), (11, 10)] {
        assert_eq!(
            health_change::HealthEventPage::new(page, total),
            Err(health_change::HealthEvidenceError::InvalidPage)
        );
    }

    let resources = [
        resource_key_named("lambda-1"),
        resource_key_named("lambda-2"),
        resource_key_named("lambda-3"),
        resource_key_named("lambda-4"),
    ];
    let event = |page| {
        HealthEventFixture {
            event_arn: String::from(
                "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980",
            ),
            source_id: String::from("health:lambda:page-delivery"),
            delivery: health_change::HealthEventDelivery {
                status_code: Some(health_change::HealthStatusCode::Open),
                page,
            },
            affected_resources: Some(resources.to_vec()),
            start: String::from("Thu, 27 Aug 2026 13:19:03 GMT"),
            end: None,
            ..valid_event_fixture()
        }
        .record()
    };

    for (page, is_partial) in [
        (Some(page_one_of_ten), true),
        (Some(page_one_of_one), false),
    ] {
        let changes =
            health_change::parse_health_batch([event(page)]).expect("Lambda page event parses");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].delivery().page, page);
        assert_eq!(
            changes[0]
                .delivery()
                .page
                .is_some_and(|item_page| item_page.is_partial()),
            is_partial
        );
        assert_eq!(changes[0].affected_resources(), Some(resources.as_slice()));

        let calendar = build_calendar_entries(&changes, &[], &[], &[])
            .expect("Lambda page event reaches calendar");
        assert_eq!(calendar.dated().len(), 1);
        assert_eq!(
            calendar.dated()[0].kind,
            CalendarSignalKind::HealthChange {
                category: health_change::HealthEventCategory::ScheduledChange,
                status: health_change::HealthEventStatus::Scheduled,
                delivery: health_change::HealthEventDelivery {
                    status_code: Some(health_change::HealthStatusCode::Open),
                    page,
                },
            }
        );
        match &calendar.dated()[0].target {
            CalendarTarget::HealthChange {
                resources: actual, ..
            } => {
                assert_eq!(*actual, Some(resources.as_slice()));
            }
            _ => assert!(false, "calendar changed Lambda Health target"),
        }
    }

    let missing_page = event(None);
    let changes = health_change::parse_health_batch([missing_page])
        .expect("Lambda event without page metadata parses");
    assert_eq!(changes[0].delivery().page, None);
    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("Lambda event without page metadata reaches calendar");
    assert_eq!(
        calendar.dated()[0].kind,
        CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery {
                status_code: Some(health_change::HealthStatusCode::Open),
                page: None,
            },
        }
    );
}

#[test]
fn lambda_planned_lifecycle_rfc2822_timestamp_reaches_calendar_exactly() {
    let lambda_event = |start: &str| {
        HealthEventFixture {
            event_arn: String::from(
                "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980",
            ),
            source_id: String::from("health:lambda:planned-lifecycle"),
            affected_resources: None,
            start: String::from(start),
            end: None,
            ..valid_event_fixture()
        }
        .record()
    };

    let changes =
        health_change::parse_health_batch([lambda_event("Thu, 27 Aug 2026 13:19:03 GMT")])
            .expect("published Lambda planned-lifecycle event parses");
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].event_arn(),
        "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980"
    );
    assert_eq!(
        changes[0].start(),
        EpochMillis::new(1_787_836_743_000).expect("valid event instant")
    );
    assert_eq!(changes[0].end(), None);

    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("Lambda planned-lifecycle event reaches calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar.dated().first().expect("calendar retained event");
    assert_eq!(
        entry.date,
        inventory_assessment::ops::calendar::parse_date("2026-08-27").expect("valid event date")
    );
    assert_eq!(entry.source_id, "health:lambda:planned-lifecycle");
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_787_836_743_000)
    );
    assert_eq!(entry.end_instant, None);
    assert_eq!(
        entry.kind,
        CalendarSignalKind::HealthChange {
            category: health_change::HealthEventCategory::ScheduledChange,
            status: health_change::HealthEventStatus::Scheduled,
            delivery: health_change::HealthEventDelivery::default(),
        }
    );
    match &entry.target {
        CalendarTarget::HealthChange {
            event_arn,
            region,
            resources,
        } => {
            assert_eq!(
                *event_arn,
                "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980"
            );
            assert_eq!(region.as_str(), "us-west-2");
            assert_eq!(*resources, None);
        }
        _ => assert!(false, "calendar changed the AWS Health origin"),
    }

    for malformed in [
        "Fri, 27 Aug 2026 13:19:03 GMT",
        "Funday, 27 Aug 2026 13:19:03 GMT",
        "Thu, 30 Feb 2026 13:19:03 GMT",
    ] {
        assert_eq!(
            health_change::parse_health_batch([lambda_event(malformed)]),
            Err(health_change::HealthEvidenceError::InvalidTimestamp(
                health_change::TimestampField::Start,
            )),
            "malformed date must not be accepted: {malformed}"
        );
    }
}

#[test]
fn single_digit_gmt_start_and_end_reach_calendar_and_recover_after_bad_end() {
    let event_with_end = |source_id: &str, end: &str| {
        HealthEventFixture {
            event_arn: String::from(
                "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980",
            ),
            source_id: String::from(source_id),
            start: String::from("Fri, 3 Jun 2022 05:01:10 GMT"),
            end: Some(String::from(end)),
            ..valid_event_fixture()
        }
        .record()
    };

    let source_id = "health:lambda:single-digit-gmt";
    let changes = health_change::parse_health_batch([event_with_end(
        source_id,
        "Fri, 3 Jun 2022 06:02:11 GMT",
    )])
    .expect("single-digit GMT start and end parse through the public batch API");
    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("single-digit GMT interval reaches the calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar.dated().first().expect("calendar retained event");
    assert_eq!(entry.source_id, source_id);
    assert_eq!(
        entry.date,
        inventory_assessment::ops::calendar::parse_date("2022-06-03")
            .expect("valid Gregorian date")
    );
    assert_eq!(
        entry.instant.map(EpochMillis::value),
        Some(1_654_232_470_000)
    );
    assert_eq!(
        entry.end_instant.map(EpochMillis::value),
        Some(1_654_236_131_000)
    );

    assert_eq!(
        health_change::parse_health_batch([event_with_end(
            "health:lambda:malformed-gmt-end",
            "Thu, 3 Jun 2022 06:02:11 GMT",
        )]),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::End,
        ))
    );

    let recovered_source = "health:lambda:single-digit-gmt-recovered";
    let recovered = health_change::parse_health_batch([event_with_end(
        recovered_source,
        "Fri, 3 Jun 2022 06:02:11 GMT",
    )])
    .expect("fresh valid GMT interval parses after malformed end");
    let recovered_calendar = build_calendar_entries(&recovered, &[], &[], &[])
        .expect("fresh GMT interval reaches the calendar");
    assert_eq!(recovered_calendar.dated().len(), 1);
    assert!(recovered_calendar.undated().is_empty());
    assert!(recovered_calendar.rejected().is_empty());
    let recovered_entry = recovered_calendar
        .dated()
        .first()
        .expect("calendar retained fresh event");
    assert_eq!(recovered_entry.source_id, recovered_source);
    assert_eq!(
        recovered_entry.instant.map(EpochMillis::value),
        Some(1_654_232_470_000)
    );
    assert_eq!(
        recovered_entry.end_instant.map(EpochMillis::value),
        Some(1_654_236_131_000)
    );
}

#[test]
fn aws_health_arn_fields_are_validated_and_supported_regions_reach_calendar() {
    for event_arn in [
        "arn:aws:health:us west-2::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/ARN_FIELD",
        "arn:aws:health::12345678901:event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/ARN_FIELD",
        "arn:aws:health:us-west-2:12345678901x:event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/ARN_FIELD",
    ] {
        assert_eq!(
            HealthEventFixture {
                event_arn: String::from(event_arn),
                ..valid_event_fixture()
            }
            .build(),
            Err(health_change::HealthEvidenceError::InvalidEventArn)
        );
    }

    assert_aws_health_arn_reaches_calendar(
        "arn:aws:health:us-west-2:123456789012:event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/ARN_FIELD",
        Region::parse("us-west-2").expect("valid standard region"),
        "us-west-2",
    );
    assert_aws_health_arn_reaches_calendar(
        "arn:aws:health:us-east-1::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/STANDARD",
        Region::parse("us-east-1").expect("valid standard region"),
        "us-east-1",
    );
    assert_aws_health_arn_reaches_calendar(
        "arn:aws-us-gov:health:us-gov-west-1::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/GOV",
        Region::parse("us-gov-west-1").expect("valid GovCloud region"),
        "us-gov-west-1",
    );
    assert_aws_health_arn_reaches_calendar(
        "arn:aws:health:global::event/EC2/AWS_EC2_SYSTEM_MAINTENANCE_EVENT/GLOBAL",
        Region::Global,
        "global",
    );
}

#[test]
fn unrelated_health_category_is_ignored_without_validating_scheduled_fields() {
    assert_eq!(
        health_change::parse_health_change(unrelated_event()),
        Ok(None)
    );
}

#[test]
fn unrelated_health_category_does_not_consume_affected_resources() {
    use std::cell::Cell;

    let event = unrelated_event();
    let consumed = Cell::new(false);
    let resources = std::iter::once_with(|| {
        consumed.set(true);
        resource_key()
    });

    let ignored = event
        .try_with_affected_resources(resources)
        .and_then(health_change::parse_health_change);
    assert_eq!(ignored, Ok(None));
    assert!(!consumed.get());
}

#[test]
fn health_and_lifecycle_calendar_flow_recovers_after_malformed_batch() {
    let lifecycle = [lifecycle_signal()];
    let initial = health_change::parse_health_batch([valid_event()]).expect("valid health batch");
    let calendar = build_calendar_entries(&initial, &lifecycle, &[], &[])
        .expect("mixed health and lifecycle inputs fit the calendar");
    assert_eq!(calendar.dated().len(), 2);
    assert!(calendar.undated().is_empty());
    assert!(calendar.dated().iter().any(|entry| {
        entry.source_id == "health:record:1"
            && entry.kind
                == (CalendarSignalKind::HealthChange {
                    category: health_change::HealthEventCategory::ScheduledChange,
                    status: health_change::HealthEventStatus::Scheduled,
                    delivery: health_change::HealthEventDelivery::default(),
                })
    }));
    assert!(calendar.dated().iter().any(|entry| {
        entry.source_id == "lifecycle:test:1"
            && entry.kind
                == CalendarSignalKind::UnknownLifecycle(
                    inventory_assessment::ops::calendar::MilestoneKind::Block,
                )
    }));

    let malformed = HealthEventFixture {
        start: String::from("2031-02-30T12:00:00Z"),
        ..valid_event_fixture()
    }
    .record();
    assert_eq!(
        health_change::parse_health_batch([valid_event(), malformed]),
        Err(health_change::HealthEvidenceError::InvalidTimestamp(
            health_change::TimestampField::Start
        ))
    );

    let fresh = HealthEventFixture {
        source_id: String::from("health:record:fresh-recovery"),
        ..valid_event_fixture()
    }
    .record();
    let recovered = health_change::parse_health_batch([fresh]).expect("fresh health batch");
    let recovered_calendar = build_calendar_entries(&recovered, &lifecycle, &[], &[])
        .expect("fresh mixed inputs fit the calendar");
    assert_eq!(recovered_calendar.dated().len(), 2);
    assert!(recovered_calendar.dated().iter().any(|entry| {
        entry.source_id == "health:record:fresh-recovery"
            && entry.instant.map(EpochMillis::value) == Some(1_933_156_800_000)
            && entry.end_instant.map(EpochMillis::value) == Some(1_933_160_400_000)
    }));
    assert!(
        recovered_calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "lifecycle:test:1")
    );
    assert!(
        !recovered_calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "health:record:1")
    );
}

#[test]
fn calendar_enforces_aggregate_public_entry_limit_and_recovers() {
    let lifecycle = [lifecycle_signal()];
    let at_limit = parsed_health_events(MAX_CALENDAR_ENTRIES - 1);
    let calendar = build_calendar_entries(&at_limit, &lifecycle, &[], &[])
        .expect("health and lifecycle entries exactly fill the public calendar bound");
    assert_eq!(calendar.dated().len(), MAX_CALENDAR_ENTRIES);
    assert!(
        calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "lifecycle:test:1")
    );

    let over_limit = parsed_health_events(MAX_CALENDAR_ENTRIES);
    assert_eq!(over_limit.len(), MAX_CALENDAR_ENTRIES);
    assert_eq!(
        build_calendar_entries(&over_limit, &lifecycle, &[], &[]),
        Err(inventory_assessment::ops::maintenance_calendar::CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES,
        })
    );

    let fresh = HealthEventFixture {
        source_id: String::from("health:aggregate:fresh-recovery"),
        affected_resources: None,
        ..valid_event_fixture()
    }
    .record();
    let recovered = health_change::parse_health_batch([fresh]).expect("fresh public batch");
    let next_calendar = build_calendar_entries(&recovered, &lifecycle, &[], &[])
        .expect("fresh mixed inputs fit the aggregate bound");
    assert_eq!(next_calendar.dated().len(), 2);
    assert!(
        next_calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "health:aggregate:fresh-recovery")
    );
    assert!(
        next_calendar
            .dated()
            .iter()
            .any(|entry| entry.source_id == "lifecycle:test:1")
    );
}

#[test]
fn calendar_receives_only_exact_health_instants() {
    for (fraction, exact) in [("1250", true), ("1251", false), ("1250000001", false)] {
        let record = HealthEventFixture {
            start: format!("2031-04-05T12:00:00.{fraction}Z"),
            ..valid_event_fixture()
        }
        .record();
        if exact {
            let changes =
                health_change::parse_health_batch([record]).expect("exact timestamp accepted");
            let calendar = build_calendar_entries(&changes, &[], &[], &[])
                .expect("valid health event fits in calendar");
            assert_eq!(calendar.dated().len(), 1);
            assert_eq!(
                calendar.dated()[0].instant.map(|value| value.value()),
                Some(1_933_156_800_125)
            );
        } else {
            assert_eq!(
                health_change::parse_health_batch([record]),
                Err(health_change::HealthEvidenceError::InvalidTimestamp(
                    health_change::TimestampField::Start
                ))
            );
        }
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
