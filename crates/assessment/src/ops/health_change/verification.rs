use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};

use super::decision::TimestampRejection;
use super::timestamp::{ChangeMetadata, retain_typed_timestamps};
use super::{
    HealthBatchStage, HealthEventCategory, HealthEventRecord, HealthEventStatus,
    HealthEvidenceError, TimestampField, parse_health_batch_report, parse_health_change,
};

const EVENT_ARN: &str = "arn:aws:health:us-east-1::event/EC2/EC2_INSTANCE_RETIREMENT_SCHEDULED/EC2_INSTANCE_RETIREMENT_SCHEDULED_ABC123-DEF456";
const START: &str = "2031-04-05T12:00:00Z";
const END: &str = "2031-04-05T13:00:00Z";

fn event(start: &str, source: &str) -> HealthEventRecord {
    event_interval(start, END, source)
}

fn event_interval(start: &str, end: &str, source: &str) -> HealthEventRecord {
    HealthEventRecord {
        event_arn: String::from(EVENT_ARN),
        source_id: String::from(source),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        delivery: Default::default(),
        affected_resources: None,
        region: Region::Global,
        start: String::from(start),
        end: Some(String::from(end)),
    }
}

fn resource_key() -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("AWS::EC2::Instance").ok()?,
        id: ResourceId::parse("i-0123456789abcdef0").ok()?,
    })
}

struct LowHintTargets {
    remaining: usize,
    resource: ResourceKey,
}

impl Iterator for LowHintTargets {
    type Item = ResourceKey;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        Some(self.resource.clone())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

#[kani::proof]
fn validated_instants_supply_the_exact_milliseconds_used_for_retention() {
    let start_millis = kani::any::<i64>() & i64::MAX;
    let end_millis = kani::any::<Option<i64>>().map(|end| end & i64::MAX);

    let start = EpochMillis::new(start_millis).expect("nonnegative start");
    let end = end_millis.map(|end| EpochMillis::new(end).expect("nonnegative end"));
    let observed = retain_typed_timestamps(
        ChangeMetadata {
            arn: (),
            source: (),
            status: (),
            region: (),
            targets: None::<()>,
        },
        start,
        end,
    )
    .map(|change| {
        assert_eq!(change.targets, None);
        (change.start.value(), change.end.map(EpochMillis::value))
    });
    let expected = match end_millis {
        Some(end) if end < start_millis => Err(TimestampRejection::ReversedInterval),
        _ => Ok((start_millis, end_millis)),
    };
    assert_eq!(observed, expected);
    kani::cover!(start_millis == 0 && end_millis.is_none() && observed.is_ok());
    kani::cover!(start_millis == i64::MAX && end_millis == Some(i64::MAX) && observed.is_ok());
    kani::cover!(start_millis == 0 && end_millis == Some(1) && observed.is_ok());
    kani::cover!(start_millis == 1 && end_millis == Some(0) && observed.is_err());
}

#[kani::proof]
#[kani::unwind(128)]
fn missing_targets_preserve_exact_eventbridge_and_rfc3339_instants() {
    const GMT: &str = "Fri, 3 Jun 2022 05:01:10 GMT";
    const WRONG_WEEKDAY: &str = "Thu, 3 Jun 2022 05:01:10 GMT";
    const RFC_BEFORE: &str = "2022-06-03T07:01:09.999+02:00";
    const RFC_AFTER: &str = "2022-06-03T07:01:10.001+02:00";
    const MILLIS: i64 = 1_654_232_470_000;

    let pair: Option<bool> = kani::any();
    let alternate: bool = kani::any();
    let (start, end, expected) = match (pair, alternate) {
        (None, false) => (GMT, RFC_AFTER, Ok(Some((MILLIS, Some(MILLIS + 1))))),
        (None, true) => (RFC_BEFORE, GMT, Ok(Some((MILLIS - 1, Some(MILLIS))))),
        (Some(false), false) => (GMT, GMT, Ok(Some((MILLIS, Some(MILLIS))))),
        (Some(false), true) => (GMT, RFC_BEFORE, Err(HealthEvidenceError::ReversedInterval)),
        (Some(true), false) => (
            WRONG_WEEKDAY,
            RFC_AFTER,
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start)),
        ),
        (Some(true), true) => (
            RFC_BEFORE,
            WRONG_WEEKDAY,
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End)),
        ),
    };
    let observed = parse_health_change(event_interval(start, end, "health:record:mixed-formats"))
        .map(|outcome| {
            outcome.map(|change| {
                assert_eq!(change.event_arn(), EVENT_ARN);
                assert_eq!(change.affected_resources(), None);
                (change.start().value(), change.end().map(EpochMillis::value))
            })
        });
    assert_eq!(observed, expected);
    kani::cover!(pair.is_none() && !alternate && observed.is_ok());
    kani::cover!(pair.is_none() && alternate && observed.is_ok());
    kani::cover!(pair == Some(false) && !alternate && observed.is_ok());
    kani::cover!(observed == Err(HealthEvidenceError::ReversedInterval));
    kani::cover!(observed == Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start)));
    kani::cover!(observed == Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End)));
}

#[kani::proof]
fn missing_targets_are_retained_without_fabricating_a_target() {
    let result = parse_health_change(event(START, "health:record:1"));
    kani::cover!(
        matches!(&result, Ok(Some(_))),
        "missing target event is retained"
    );
    match result {
        Ok(Some(change)) => {
            assert_eq!(change.event_arn(), EVENT_ARN);
            assert_eq!(change.affected_resources(), None);
            assert_eq!(change.start().value(), 1_933_156_800_000);
            assert_eq!(change.end().map(|end| end.value()), Some(1_933_160_400_000));
        }
        _ => assert!(false),
    }
}

#[kani::proof]
fn missing_targets_accept_equal_timestamp_interval() {
    let result = parse_health_change(event_interval(START, START, "health:record:equal"));
    kani::cover!(
        matches!(&result, Ok(Some(_))),
        "equal missing-target interval is accepted"
    );
    match result {
        Ok(Some(change)) => {
            assert_eq!(change.affected_resources(), None);
            assert_eq!(change.start().value(), 1_933_156_800_000);
            assert_eq!(change.end().map(|end| end.value()), Some(1_933_156_800_000));
        }
        _ => assert!(false),
    }
}

#[kani::proof]
fn missing_targets_accept_adjacent_millisecond_timestamp_interval() {
    let result = parse_health_change(event_interval(
        START,
        "2031-04-05T12:00:00.001Z",
        "health:record:adjacent-millisecond",
    ));
    kani::cover!(
        matches!(&result, Ok(Some(_))),
        "adjacent missing-target interval is accepted"
    );
    match result {
        Ok(Some(change)) => {
            assert_eq!(change.affected_resources(), None);
            assert_eq!(change.start().value(), 1_933_156_800_000);
            assert_eq!(change.end().map(|end| end.value()), Some(1_933_156_800_001));
        }
        _ => assert!(false),
    }
}

#[kani::proof]
fn symbolic_same_day_adjacent_millisecond_interval_is_admitted_and_preserved() {
    let start_millis: u8 = kani::any();
    kani::assume(start_millis <= 2);
    kani::cover!(start_millis == 0, "first intraday millisecond covered");
    kani::cover!(
        start_millis == 2,
        "last bounded intraday millisecond covered"
    );

    let (start, end) = match start_millis {
        0 => ("2031-04-05T12:00:00.000Z", "2031-04-05T12:00:00.001Z"),
        1 => ("2031-04-05T12:00:00.001Z", "2031-04-05T12:00:00.002Z"),
        _ => ("2031-04-05T12:00:00.002Z", "2031-04-05T12:00:00.003Z"),
    };
    let result = parse_health_change(event_interval(
        start,
        end,
        "health:record:symbolic-adjacent-millisecond",
    ));
    kani::cover!(
        matches!(&result, Ok(Some(_))),
        "symbolic adjacent-millisecond interval is admitted"
    );

    match result {
        Ok(Some(change)) => {
            let expected_start = 1_933_156_800_000 + i64::from(start_millis);
            assert_eq!(change.start().value(), expected_start);
            assert_eq!(
                change.end().map(|end| end.value()),
                Some(expected_start + 1)
            );
            assert_eq!(change.affected_resources(), None);
        }
        _ => assert!(false),
    }
}

#[kani::proof]
fn missing_targets_reject_adjacent_millisecond_reversed_timestamp_interval() {
    let result = parse_health_change(event_interval(
        START,
        "2031-04-05T11:59:59.999Z",
        "health:record:reversed-millisecond",
    ));
    kani::cover!(matches!(
        &result,
        Err(HealthEvidenceError::ReversedInterval)
    ));
    assert_eq!(result, Err(HealthEvidenceError::ReversedInterval));
}

#[kani::proof]
fn missing_targets_reject_malformed_start_timestamp() {
    let result = parse_health_change(event_interval(
        "2031-02-30T12:00:00Z",
        END,
        "health:record:malformed-start",
    ));
    kani::cover!(matches!(
        &result,
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
    ));
    assert_eq!(
        result,
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
    );
}

#[kani::proof]
fn missing_targets_reject_malformed_end_timestamp() {
    let result = parse_health_change(event_interval(
        START,
        "2031-02-30T13:00:00Z",
        "health:record:malformed-end",
    ));
    kani::cover!(matches!(
        &result,
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End))
    ));
    assert_eq!(
        result,
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End))
    );
}

#[kani::proof]
fn valid_invalid_valid_batch_reports_index_and_recovers_without_partial_publication() {
    let result = parse_health_batch_report([
        event(START, "health:record:1"),
        event("2031-02-30T12:00:00Z", "health:record:2"),
        event(START, "health:record:3"),
    ]);
    kani::cover!(result.is_err(), "malformed event rejects batch");
    assert_eq!(
        result,
        Err(super::HealthBatchError {
            record_index: 1,
            stage: HealthBatchStage::Timestamp,
            source: HealthEvidenceError::InvalidTimestamp(TimestampField::Start),
        })
    );

    let recovered = parse_health_batch_report([event(START, "health:record:recovery")]);
    kani::cover!(recovered.is_ok(), "fresh batch succeeds after rejection");
    match recovered {
        Ok(changes) => {
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].source_id(), "health:record:recovery");
        }
        Err(_) => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(4100)]
fn low_hint_target_iterator_obeys_count_boundary() {
    let count: u16 = kani::any();
    let count = usize::from(count).min(4097);
    kani::cover!(count == 4096, "maximum target count is reachable");
    kani::cover!(count == 4097, "first over-limit target count is reachable");
    let Some(resource) = resource_key() else {
        assert!(false);
        return;
    };
    let input = event(START, "health:record:targets");
    let resources = LowHintTargets {
        remaining: count,
        resource: resource.clone(),
    };
    let result = input.try_with_affected_resources(resources);
    if count <= 4096 {
        kani::cover!(result.is_ok(), "bounded low-hint iterator is admitted");
        match result {
            Ok(input) => match parse_health_change(input) {
                Ok(Some(change)) => {
                    assert_eq!(change.affected_resources().map(<[_]>::len), Some(count));
                    assert!(change.affected_resources().is_some_and(|targets| {
                        targets.iter().all(|target| target == &resource)
                    }));
                }
                _ => assert!(false),
            },
            Err(_) => assert!(false),
        }
    } else {
        kani::cover!(result.is_err(), "first over-limit target count is rejected");
        assert_eq!(result, Err(HealthEvidenceError::TooManyAffectedResources));
    }
}

#[kani::proof]
fn unrelated_category_is_ignored_without_parsing_timestamp() {
    let mut record = event("not-a-timestamp", "");
    record.category = HealthEventCategory::Other;
    assert_eq!(parse_health_change(record), Ok(None));
}
