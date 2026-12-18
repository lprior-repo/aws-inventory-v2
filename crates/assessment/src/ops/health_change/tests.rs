use super::{
    HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
    MAX_HEALTH_BATCH_RECORDS, parse_health_batch,
};
use inventory_core::inventory::Region;

const VALID_EVENT_ARN: &str = "arn:aws:health:us-east-1::event/EC2/EC2_INSTANCE_RETIREMENT_SCHEDULED/EC2_INSTANCE_RETIREMENT_SCHEDULED_ABC123-DEF456";

fn record(category: HealthEventCategory, index: usize) -> HealthEventRecord {
    HealthEventRecord {
        event_arn: String::from(VALID_EVENT_ARN),
        source_id: format!("health:record:{index}"),
        category,
        status: HealthEventStatus::Scheduled,
        delivery: Default::default(),
        affected_resources: None,
        region: Region::Global,
        start: String::from("2031-04-05T12:00:00Z"),
        end: None,
    }
}

#[test]
fn batch_cap_counts_ignored_records() {
    let accepted = parse_health_batch(
        (0..MAX_HEALTH_BATCH_RECORDS).map(|index| record(HealthEventCategory::Other, index)),
    );
    assert_eq!(accepted, Ok(Vec::new()));

    let rejected = parse_health_batch(
        (0..=MAX_HEALTH_BATCH_RECORDS).map(|index| record(HealthEventCategory::Other, index)),
    );
    assert_eq!(rejected, Err(HealthEvidenceError::TooManyBatchRecords));
}

#[test]
fn batch_admits_exactly_the_maximum_scheduled_records() {
    let changes = parse_health_batch(
        (0..MAX_HEALTH_BATCH_RECORDS)
            .map(|index| record(HealthEventCategory::ScheduledChange, index)),
    )
    .expect("the maximum bounded batch should be accepted");

    assert_eq!(changes.len(), MAX_HEALTH_BATCH_RECORDS);
    assert_eq!(changes[0].event_arn(), VALID_EVENT_ARN);
    assert_eq!(
        changes[MAX_HEALTH_BATCH_RECORDS - 1].source_id(),
        "health:record:4095"
    );
}
