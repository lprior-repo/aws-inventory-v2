use inventory_core::{EpochMillis, Region, ResourceKey};
use thiserror::Error;

use super::instant::parse_utc;

mod decision;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthEventCategory {
    ScheduledChange,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthEventStatus {
    Scheduled,
    Upcoming,
    Ongoing,
    Completed,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub struct HealthEventRecord {
    pub event_arn: String,
    pub category: HealthEventCategory,
    pub status: HealthEventStatus,
    pub affected_resources: Option<Vec<ResourceKey>>,
    pub region: Region,
    pub start: String,
    pub end: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledChange {
    pub event_arn: String,
    pub category: HealthEventCategory,
    pub status: HealthEventStatus,
    pub affected_resources: Vec<ResourceKey>,
    pub region: Region,
    pub start: EpochMillis,
    pub end: EpochMillis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampField {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum HealthEvidenceError {
    #[error("scheduled-change event identity cannot be empty")]
    EmptyEventArn,
    #[error("invalid scheduled-change timestamp: {0:?}")]
    InvalidTimestamp(TimestampField),
    #[error("scheduled-change end precedes its start")]
    ReversedInterval,
}

pub fn parse_health_change(
    input: HealthEventRecord,
) -> Result<Option<ScheduledChange>, HealthEvidenceError> {
    if input.category != HealthEventCategory::ScheduledChange {
        return Ok(None);
    }
    if input.event_arn.is_empty() {
        return Err(HealthEvidenceError::EmptyEventArn);
    }
    let start = parse_utc(&input.start)
        .map_err(|_| HealthEvidenceError::InvalidTimestamp(TimestampField::Start))?;
    let end = parse_utc(&input.end)
        .map_err(|_| HealthEvidenceError::InvalidTimestamp(TimestampField::End))?;
    if !decision::interval_is_ordered(start.value(), end.value()) {
        return Err(HealthEvidenceError::ReversedInterval);
    }
    Ok(Some(ScheduledChange {
        event_arn: input.event_arn,
        category: input.category,
        status: input.status,
        affected_resources: match input.affected_resources {
            Some(resources) => resources,
            None => Vec::new(),
        },
        region: input.region,
        start,
        end,
    }))
}

#[cfg(kani)]
mod verification {
    use super::{
        HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
        TimestampField, parse_health_change,
    };
    use inventory_core::Region;

    #[kani::proof]
    fn missing_targets_remain_empty_in_retained_event() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-04-05T12:00:00Z"),
            end: String::from("2031-04-05T13:00:00Z"),
        });
        kani::cover!(result.is_ok(), "missing-target event is represented");
        match result {
            Ok(Some(event)) => {
                assert_eq!(event.event_arn, "arn:test:health:e1");
                assert_eq!(event.affected_resources.len(), 0);
                assert_eq!(event.start.value(), 1_933_156_800_000);
                assert_eq!(event.end.value(), 1_933_160_400_000);
            }
            _ => assert!(false),
        }
    }

    #[kani::proof]
    fn malformed_start_after_valid_shape_is_rejected() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-02-30T12:00:00Z"),
            end: String::from("2031-04-05T13:00:00Z"),
        });
        kani::cover!(result.is_err(), "invalid start timestamp rejected");
        assert_eq!(
            result,
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
        );
    }
}
