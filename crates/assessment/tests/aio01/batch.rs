use super::{
    HealthEventFixture, health_event_arn, health_event_arn_with_length, resource_key,
    resource_key_named, unrelated_event, valid_event_fixture,
};
use inventory_assessment::ops::health_change::{
    HealthBatchError, HealthBatchStage, HealthEventCategory, HealthEventRecord,
    HealthEventRecordInput, HealthEventStatus, HealthEvidenceError, MAX_EVENT_ARN_BYTES,
    MAX_HEALTH_BATCH_EVIDENCE_BYTES, MAX_HEALTH_BATCH_RECORDS, MAX_HEALTH_BATCH_TARGETS,
    ScheduledChange, TimestampField, parse_health_batch_report,
};
use std::iter::{from_fn, repeat_n, repeat_with};

const START: &str = "2031-04-05T12:00:00Z";
const END: &str = "2031-04-05T13:00:00Z";
const MALFORMED_START: &str = "2031-02-30T12:00:00Z";
const OVER_RECORD_LIMIT: usize = MAX_HEALTH_BATCH_RECORDS + 1;
const TWO_TARGET_RECORDS: usize = MAX_HEALTH_BATCH_TARGETS / 2;

#[test]
fn ignored_records_count_toward_the_record_limit() {
    assert_eq!(
        parse_health_batch_report(repeat_with(unrelated_event).take(MAX_HEALTH_BATCH_RECORDS)),
        Ok(Vec::new())
    );
    for overflow in [unrelated_event(), malformed_event()] {
        let records = repeat_with(unrelated_event)
            .take(MAX_HEALTH_BATCH_RECORDS)
            .chain([overflow]);
        assert_eq!(
            parse_health_batch_report(records),
            Err(HealthBatchError {
                record_index: MAX_HEALTH_BATCH_RECORDS,
                stage: HealthBatchStage::RecordAdmission,
                source: HealthEvidenceError::TooManyBatchRecords,
            })
        );
    }
}

#[test]
fn malformed_first_record_wins_over_batch_length_regardless_of_size_hint() {
    for exact_size_hint in [true, false] {
        let mut records = (0..OVER_RECORD_LIMIT).map(|index| {
            if index == 0 {
                malformed_event()
            } else {
                unrelated_event()
            }
        });
        let result = if exact_size_hint {
            parse_health_batch_report(records.by_ref())
        } else {
            parse_health_batch_report(from_fn(|| records.next()))
        };
        assert_eq!(
            result,
            Err(HealthBatchError {
                record_index: 0,
                stage: HealthBatchStage::Timestamp,
                source: HealthEvidenceError::InvalidTimestamp(TimestampField::Start),
            }),
            "exact size hint: {exact_size_hint}"
        );
        assert_eq!(records.len(), MAX_HEALTH_BATCH_RECORDS);
    }
}

fn malformed_event() -> HealthEventRecord {
    HealthEventFixture {
        start: MALFORMED_START.to_owned(),
        ..valid_event_fixture()
    }
    .record()
}

fn malformed_unrelated_event() -> HealthEventRecord {
    HealthEventFixture {
        category: HealthEventCategory::Other,
        start: MALFORMED_START.to_owned(),
        end: Some(MALFORMED_START.to_owned()),
        ..valid_event_fixture()
    }
    .record()
}

#[test]
fn duplicate_affected_resource_supply_is_rejected() {
    let event = HealthEventFixture {
        affected_resources: None,
        ..valid_event_fixture()
    }
    .record()
    .try_with_affected_resources([resource_key()])
    .expect("first affected-resource supply succeeds");

    assert_eq!(
        event.try_with_affected_resources([resource_key()]),
        Err(HealthEvidenceError::AffectedResourcesAlreadySet)
    );
}

#[test]
fn batch_ignores_malformed_unrelated_timestamps_before_scheduled_rejection() {
    assert_eq!(
        parse_health_batch_report([
            valid_event_fixture().record(),
            malformed_unrelated_event(),
            malformed_event(),
        ]),
        Err(HealthBatchError {
            record_index: 2,
            stage: HealthBatchStage::Timestamp,
            source: HealthEvidenceError::InvalidTimestamp(TimestampField::Start),
        })
    );
}

fn two_target_records() -> impl Iterator<Item = HealthEventRecord> {
    let target = resource_key();
    let arn = health_event_arn(target.region.as_str(), "batch-targets");
    (0..TWO_TARGET_RECORDS).map(move |index| {
        HealthEventRecord::new(HealthEventRecordInput {
            event_arn: arn.clone(),
            source_id: format!("health:aggregate-targets:{index}"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            region: target.region.clone(),
            start: START.to_owned(),
            end: None,
        })
        .and_then(|record| record.try_with_affected_resources(repeat_n(target.clone(), 2)))
        .expect("valid two-target health record")
    })
}

#[test]
fn health_batch_enforces_aggregate_target_limit_through_public_api() {
    let accepted = parse_health_batch_report(two_target_records())
        .expect("the aggregate target limit is accepted");
    assert_eq!(accepted.len(), TWO_TARGET_RECORDS);
    assert_eq!(
        accepted
            .iter()
            .filter_map(ScheduledChange::affected_resources)
            .map(<[_]>::len)
            .sum::<usize>(),
        MAX_HEALTH_BATCH_TARGETS
    );

    assert_eq!(
        parse_health_batch_report(two_target_records().chain([malformed_event()])),
        Err(HealthBatchError {
            record_index: TWO_TARGET_RECORDS,
            stage: HealthBatchStage::BatchBudget,
            source: HealthEvidenceError::TooManyBatchTargets,
        })
    );
}

#[test]
fn health_batch_enforces_exact_evidence_byte_limit_before_timestamp_parsing() {
    const TARGETS_PER_RECORD: usize = 2048;
    const TARGET_BYTES: usize = 4095;
    const METADATA_BYTES: usize = 2048;
    const REGION: &str = "us-west-2";
    const TARGET_ID_BYTES: usize =
        TARGET_BYTES - "123456789012".len() - REGION.len() - "AWS::Test::Node".len();
    const SOURCE_BYTES: usize =
        METADATA_BYTES - MAX_EVENT_ARN_BYTES - REGION.len() - START.len() - END.len();
    const SOURCE_PREFIX_BYTES: usize = SOURCE_BYTES - 1;
    const OVER_SOURCE_BYTES: usize = SOURCE_BYTES + 1;
    const OVERSIZED_SOURCE_CAPACITY: usize = MAX_HEALTH_BATCH_EVIDENCE_BYTES + 1;

    let target = resource_key_named(&"x".repeat(TARGET_ID_BYTES));
    let record = |source_suffix: char, start: &str, source_capacity: usize| {
        let mut source_id = String::with_capacity(source_capacity);
        source_id.extend(repeat_n('s', SOURCE_PREFIX_BYTES));
        source_id.push(source_suffix);
        HealthEventRecord::new(HealthEventRecordInput {
            event_arn: health_event_arn_with_length(MAX_EVENT_ARN_BYTES),
            source_id,
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            region: target.region.clone(),
            start: start.to_owned(),
            end: Some(END.to_owned()),
        })
        .and_then(|record| {
            record.try_with_affected_resources(repeat_n(target.clone(), TARGETS_PER_RECORD))
        })
        .expect("each record individually fits its evidence budget")
    };

    let accepted = parse_health_batch_report([
        record('s', START, OVER_SOURCE_BYTES),
        unrelated_event(),
        record('s', START, OVERSIZED_SOURCE_CAPACITY),
    ])
    .expect("exactly 16 MiB of scheduled evidence is accepted despite spare source capacity");
    let source_id = "s".repeat(SOURCE_BYTES);
    assert_eq!(accepted.len(), 2);
    assert!(accepted.iter().all(|change| {
        change.source_id() == source_id.as_str()
            && change.affected_resources().map(<[_]>::len) == Some(TARGETS_PER_RECORD)
    }));
    drop(accepted);

    for start in [START, MALFORMED_START] {
        assert_eq!(
            parse_health_batch_report([
                record('s', START, OVER_SOURCE_BYTES),
                unrelated_event(),
                record('é', start, OVERSIZED_SOURCE_CAPACITY),
            ]),
            Err(HealthBatchError {
                record_index: 2,
                stage: HealthBatchStage::BatchBudget,
                source: HealthEvidenceError::TooManyBatchEvidenceBytes,
            })
        );
    }
}
