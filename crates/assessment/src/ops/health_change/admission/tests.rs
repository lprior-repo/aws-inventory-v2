use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

use super::{BatchBudget, EventBudget, EventMetadata, MAX_HEALTH_BATCH_EVIDENCE_BYTES};
use crate::ops::health_change::{HealthEventCategory, HealthEventRecord, HealthEventStatus};

fn resource_key() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::parse("us-east-1").expect("valid region"),
        kind: Kind::parse("AWS::Test::Node").expect("valid kind"),
        id: ResourceId::parse("node-1").expect("valid resource id"),
    }
}

fn record(resource_count: usize) -> HealthEventRecord {
    HealthEventRecord {
        event_arn: String::from("arn:aws:health:us-east-1::event/EC2/TYPE/ID"),
        source_id: String::from("health:source"),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        delivery: Default::default(),
        affected_resources: Some(vec![resource_key(); resource_count]),
        region: Region::Global,
        start: String::from("2031-04-05T12:00:00Z"),
        end: None,
    }
}

#[test]
fn event_target_admission_checks_the_maximum_count_without_overallocating() {
    let resource = resource_key();
    let mut budget = EventBudget::new(&EventMetadata {
        event_arn: "arn",
        source_id: "source",
        region: &Region::Global,
        start: None,
        end: None,
    })
    .expect("metadata admitted");
    for _ in 0..4096 {
        budget
            .admit_target(&resource)
            .expect("bounded target admitted");
    }
    assert_eq!(
        budget.admit_target(&resource),
        Err(crate::ops::health_change::HealthEvidenceError::TooManyAffectedResources)
    );
}

#[test]
fn batch_budget_counts_targets_and_retained_bytes_before_record_acceptance() {
    let mut budget = BatchBudget::default();
    let first = record(2048);
    let second = record(2048);
    budget.admit(&first).expect("first 2048 targets admitted");
    budget
        .admit(&second)
        .expect("aggregate 4096 targets admitted");

    assert_eq!(
        budget.admit(&record(1)),
        Err(crate::ops::health_change::HealthEvidenceError::TooManyBatchTargets)
    );

    let mut byte_budget = BatchBudget::default();
    byte_budget.bytes = MAX_HEALTH_BATCH_EVIDENCE_BYTES;
    assert_eq!(
        byte_budget.admit(&record(0)),
        Err(crate::ops::health_change::HealthEvidenceError::TooManyBatchEvidenceBytes)
    );
}

#[test]
fn unrelated_categories_do_not_consume_aggregate_health_budgets() {
    let mut budget = BatchBudget::default();
    let mut unrelated = record(0);
    unrelated.category = HealthEventCategory::Other;
    unrelated.affected_resources = Some(vec![resource_key(); 4097]);
    unrelated.start = "x".repeat(MAX_HEALTH_BATCH_EVIDENCE_BYTES);

    assert_eq!(budget.admit(&unrelated), Ok(()));
    budget
        .admit(&record(0))
        .expect("later scheduled record still admitted");
}
