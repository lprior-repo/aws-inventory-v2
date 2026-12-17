use inventory_core::inventory::{EpochMillis, Region, ResourceKey};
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
    pub source_id: String,
    pub category: HealthEventCategory,
    pub status: HealthEventStatus,
    pub affected_resources: Option<Vec<ResourceKey>>,
    pub region: Region,
    pub start: String,
    pub end: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledChange(Retained);

type Retained =
    decision::Change<String, HealthEventStatus, Region, Option<Vec<ResourceKey>>, EpochMillis>;

impl ScheduledChange {
    pub fn new(
        event_arn: String,
        source_id: String,
        status: HealthEventStatus,
        affected_resources: Option<Vec<ResourceKey>>,
        region: Region,
        start: EpochMillis,
        end: Option<EpochMillis>,
    ) -> Result<Self, HealthEvidenceError> {
        Self::checked(decision::retain(
            event_arn,
            source_id,
            status,
            region,
            affected_resources,
            Ok(start),
            Ok(end),
        )?)
    }

    fn checked(change: Retained) -> Result<Self, HealthEvidenceError> {
        if change.arn.is_empty() {
            return Err(HealthEvidenceError::EmptyEventArn);
        }
        if change.arn.len() > MAX_EVENT_ARN_BYTES {
            return Err(HealthEvidenceError::EventArnTooLong);
        }
        if change.source.is_empty() || change.source.len() > super::calendar::MAX_SOURCE_ID_BYTES {
            return Err(HealthEvidenceError::InvalidSource);
        }
        if change
            .end
            .is_some_and(|end| !decision::interval_is_ordered(change.start.value(), end.value()))
        {
            return Err(HealthEvidenceError::ReversedInterval);
        }
        Ok(Self(change))
    }

    pub fn event_arn(&self) -> &str {
        &self.0.arn
    }

    pub fn source_id(&self) -> &str {
        &self.0.source
    }

    pub fn category(&self) -> HealthEventCategory {
        HealthEventCategory::ScheduledChange
    }

    pub fn status(&self) -> HealthEventStatus {
        self.0.status
    }

    pub fn affected_resources(&self) -> Option<&[ResourceKey]> {
        self.0.targets.as_deref()
    }

    pub fn region(&self) -> &Region {
        &self.0.region
    }

    pub fn start(&self) -> EpochMillis {
        self.0.start
    }

    pub fn end(&self) -> Option<EpochMillis> {
        self.0.end
    }
}

const MAX_EVENT_ARN_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampField {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum HealthEvidenceError {
    #[error("scheduled-change event identity cannot be empty")]
    EmptyEventArn,
    #[error("scheduled-change event identity exceeds 4096 bytes")]
    EventArnTooLong,
    #[error("scheduled-change evidence source must contain 1 to 4096 bytes")]
    InvalidSource,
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
    let retained = decision::retain(
        input.event_arn,
        input.source_id,
        input.status,
        input.region,
        input.affected_resources,
        parse_utc(&input.start)
            .map_err(|_| HealthEvidenceError::InvalidTimestamp(TimestampField::Start)),
        input
            .end
            .map(|end| {
                parse_utc(&end)
                    .map_err(|_| HealthEvidenceError::InvalidTimestamp(TimestampField::End))
            })
            .transpose(),
    )?;
    ScheduledChange::checked(retained).map(Some)
}

#[cfg(kani)]
mod verification {
    use super::{
        HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
        TimestampField, parse_health_change,
    };
    use inventory_core::inventory::Region;

    #[kani::proof]
    fn missing_targets_remain_empty_in_retained_event() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-04-05T12:00:00Z"),
            end: Some(String::from("2031-04-05T13:00:00Z")),
        });
        kani::cover!(result.is_ok(), "missing-target event is represented");
        match result {
            Ok(Some(event)) => {
                assert_eq!(event.event_arn(), "arn:test:health:e1");
                assert_eq!(event.source_id(), "health:record:1");
                assert_eq!(event.affected_resources(), None);
                assert_eq!(event.start().value(), 1_933_156_800_000);
                assert_eq!(event.end().map(|end| end.value()), Some(1_933_160_400_000));
            }
            _ => assert!(false),
        }
    }

    #[kani::proof]
    fn absent_end_is_retained_without_inventing_an_interval_bound() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-04-05T12:00:00Z"),
            end: None,
        });
        kani::cover!(result.is_ok(), "absent end is represented");
        match result {
            Ok(Some(event)) => {
                assert_eq!(event.start().value(), 1_933_156_800_000);
                assert_eq!(event.end(), None);
            }
            _ => assert!(false),
        }
    }

    #[kani::proof]
    fn explicitly_empty_targets_remain_distinct_from_missing_targets() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: Some(Vec::new()),
            region: Region::Global,
            start: String::from("2031-04-05T12:00:00Z"),
            end: Some(String::from("2031-04-05T13:00:00Z")),
        });
        kani::cover!(result.is_ok(), "explicitly empty targets accepted");
        match result {
            Ok(Some(event)) => assert_eq!(event.affected_resources(), Some([].as_slice())),
            _ => assert!(false),
        }
    }

    #[kani::proof]
    fn invalid_end_timestamp_is_rejected_as_end() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-04-05T12:00:00Z"),
            end: Some(String::from("2031-02-30T13:00:00Z")),
        });
        kani::cover!(result.is_err(), "invalid end timestamp rejected");
        assert_eq!(
            result,
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End))
        );
    }

    #[kani::proof]
    fn malformed_start_after_valid_shape_is_rejected() {
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from("2031-02-30T12:00:00Z"),
            end: Some(String::from("2031-04-05T13:00:00Z")),
        });
        kani::cover!(result.is_err(), "invalid start timestamp rejected");
        assert_eq!(
            result,
            Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
        );
    }

    #[kani::proof]
    fn missing_targets_cover_interval_and_timestamp_boundaries() {
        let case: u8 = kani::any();
        let boundary = case % 5;
        kani::cover!(boundary == 0, "equal interval accepted");
        kani::cover!(boundary == 1, "adjacent interval accepted");
        kani::cover!(boundary == 2, "reversed interval rejected");
        kani::cover!(boundary == 3, "invalid start rejected");
        kani::cover!(boundary == 4, "invalid end rejected");
        let (start, end) = match boundary {
            0 => ("2031-04-05T12:00:00Z", "2031-04-05T12:00:00Z"),
            1 => ("2031-04-05T12:00:00Z", "2031-04-05T12:00:00.001Z"),
            2 => ("2031-04-05T12:00:00.001Z", "2031-04-05T12:00:00Z"),
            3 => ("2031-02-30T12:00:00Z", "2031-04-05T13:00:00Z"),
            _ => ("2031-04-05T12:00:00Z", "2031-02-30T13:00:00Z"),
        };
        let result = parse_health_change(HealthEventRecord {
            event_arn: String::from("arn:test:health:e1"),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            affected_resources: None,
            region: Region::Global,
            start: String::from(start),
            end: Some(String::from(end)),
        });
        match boundary {
            0 => match result {
                Ok(Some(event)) => {
                    assert_eq!(event.affected_resources(), None);
                    assert_eq!(event.start().value(), 1_933_156_800_000);
                    assert_eq!(event.end().map(|end| end.value()), Some(1_933_156_800_000));
                }
                _ => assert!(false),
            },
            1 => match result {
                Ok(Some(event)) => {
                    assert_eq!(event.affected_resources(), None);
                    assert_eq!(event.start().value(), 1_933_156_800_000);
                    assert_eq!(event.end().map(|end| end.value()), Some(1_933_156_800_001));
                }
                _ => assert!(false),
            },
            2 => assert_eq!(result, Err(HealthEvidenceError::ReversedInterval)),
            3 => assert_eq!(
                result,
                Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
            ),
            _ => assert_eq!(
                result,
                Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End))
            ),
        }
    }
}
