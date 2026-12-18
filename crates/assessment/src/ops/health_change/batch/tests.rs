use super::{HealthBatchStage, parse_health_batch_report};
use crate::ops::health_change::{
    HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const EVENT_ARN: &str = "arn:aws:health:us-east-1::event/EC2/EC2_INSTANCE_RETIREMENT_SCHEDULED/EC2_INSTANCE_RETIREMENT_SCHEDULED_ABC123-DEF456";

fn record(start: &str, index: usize) -> HealthEventRecord {
    HealthEventRecord {
        event_arn: String::from(EVENT_ARN),
        source_id: format!("health:record:{index}"),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        delivery: Default::default(),
        affected_resources: None,
        region: Region::Global,
        start: String::from(start),
        end: None,
    }
}

fn resource_key() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::parse("us-east-1").expect("valid region"),
        kind: Kind::parse("AWS::Test::Node").expect("valid kind"),
        id: ResourceId::parse("node-1").expect("valid resource id"),
    }
}

#[test]
fn batch_rejects_aggregate_target_bytes_at_the_offending_record() {
    let target = ResourceKey {
        id: ResourceId::parse(&"x".repeat(4096)).expect("maximum-length resource id"),
        ..resource_key()
    };
    let mut first = record("2031-04-05T12:00:00Z", 0);
    first.affected_resources = Some(vec![target.clone(); 2048]);
    let mut second = record("2031-04-05T12:00:00Z", 1);
    second.affected_resources = Some(vec![target; 2048]);

    let error = parse_health_batch_report([first, second])
        .expect_err("aggregate retained target bytes exceed batch budget");

    assert_eq!(error.record_index, 1);
    assert_eq!(error.stage, HealthBatchStage::BatchBudget);
    assert_eq!(error.source, HealthEvidenceError::TooManyBatchEvidenceBytes);
}

struct LowHintRecords {
    remaining: usize,
}

impl Iterator for LowHintRecords {
    type Item = HealthEventRecord;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        Some(record("2031-04-05T12:00:00Z", self.remaining))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

#[test]
fn batch_record_cap_reports_first_over_limit_index_with_low_size_hint() {
    let error = parse_health_batch_report(LowHintRecords { remaining: 4097 })
        .expect_err("one record past cap is rejected");

    assert_eq!(error.record_index, 4096);
    assert_eq!(error.stage, HealthBatchStage::RecordAdmission);
    assert_eq!(error.source, HealthEvidenceError::TooManyBatchRecords);
}

#[test]
fn malformed_record_reports_index_and_timestamp_stage_without_publishing_prefix() {
    let result = parse_health_batch_report([
        record("2031-04-05T12:00:00Z", 0),
        record("2031-02-30T12:00:00Z", 1),
        record("2031-04-05T12:00:00Z", 2),
    ]);
    let error = result.expect_err("malformed batch rejects all parsed records");

    assert_eq!(error.record_index, 1);
    assert_eq!(error.stage, HealthBatchStage::Timestamp);
    assert_eq!(
        error.source,
        HealthEvidenceError::InvalidTimestamp(crate::ops::health_change::TimestampField::Start)
    );
}
