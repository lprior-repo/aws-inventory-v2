use inventory_core::inventory::{EpochMillis, Region, ResourceKey};
use thiserror::Error;

mod admission;
mod arn;
mod batch;
mod decision;
mod timestamp;

pub use self::admission::{MAX_HEALTH_BATCH_EVIDENCE_BYTES, MAX_HEALTH_BATCH_TARGETS};
use self::arn::{validate_event_arn, validate_source};
pub use self::batch::{HealthBatchError, HealthBatchStage, parse_health_batch_report};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthStatusCode {
    Open,
    Upcoming,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HealthEventPage {
    number: std::num::NonZeroU32,
    total: u32,
}

impl HealthEventPage {
    pub fn new(number: u32, total: u32) -> Result<Self, HealthEvidenceError> {
        let inner_number = std::num::NonZeroU32::new(number)
            .filter(|page| page.get() <= total)
            .ok_or(HealthEvidenceError::InvalidPage)?;
        Ok(Self {
            number: inner_number,
            total,
        })
    }

    #[must_use]
    pub fn number(self) -> u32 {
        self.number.get()
    }

    #[must_use]
    pub fn total(self) -> u32 {
        self.total
    }

    #[must_use]
    pub fn is_partial(self) -> bool {
        self.total > 1
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct HealthEventDelivery {
    pub status_code: Option<HealthStatusCode>,
    pub page: Option<HealthEventPage>,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct HealthEventRecord {
        event_arn: String => borrow &str,
        source_id: String => borrow &str,
        category: HealthEventCategory => value,
        status: HealthEventStatus => value,
        delivery: HealthEventDelivery => value,
        affected_resources: Option<Vec<ResourceKey>>,
        region: Region => borrow &Region,
        start: String,
        end: Option<String>,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthEventRecordInput {
    pub event_arn: String,
    pub source_id: String,
    pub category: HealthEventCategory,
    pub status: HealthEventStatus,
    pub region: Region,
    pub start: String,
    pub end: Option<String>,
}

impl HealthEventRecord {
    pub fn new(input: HealthEventRecordInput) -> Result<Self, HealthEvidenceError> {
        let HealthEventRecordInput {
            event_arn,
            source_id,
            category,
            status,
            region,
            start,
            end,
        } = input;
        if category == HealthEventCategory::ScheduledChange {
            validate_event_arn(&event_arn)?;
            validate_source(&source_id)?;
        }
        Ok(Self {
            event_arn,
            source_id,
            category,
            status,
            delivery: HealthEventDelivery::default(),
            affected_resources: None,
            region,
            start,
            end,
        })
    }

    #[must_use]
    pub fn with_delivery(mut self, delivery: HealthEventDelivery) -> Self {
        self.delivery = delivery;
        self
    }

    pub fn try_with_affected_resources(
        mut self,
        resources: impl IntoIterator<Item = ResourceKey>,
    ) -> Result<Self, HealthEvidenceError> {
        if self.category != HealthEventCategory::ScheduledChange {
            return Ok(self);
        }
        if self.affected_resources.is_some() {
            return Err(HealthEvidenceError::AffectedResourcesAlreadySet);
        }
        validate_event_arn(&self.event_arn)?;
        validate_source(&self.source_id)?;
        let mut budget = admission::EventBudget::new(&admission::EventMetadata {
            event_arn: &self.event_arn,
            source_id: &self.source_id,
            region: &self.region,
            start: Some(&self.start),
            end: self.end.as_deref(),
        })?;
        let mut affected_resources = Vec::new();
        for resource in resources {
            budget.admit_target(&resource)?;
            if affected_resources.len() == affected_resources.capacity() {
                let len = affected_resources.len();
                let additional = len.max(1).min(MAX_AFFECTED_RESOURCES.saturating_sub(len));
                affected_resources
                    .try_reserve_exact(additional)
                    .map_err(|_| HealthEvidenceError::Allocation)?;
            }
            affected_resources.push(resource);
        }
        self.affected_resources = Some(affected_resources);
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledChangeInput {
    pub event_arn: String,
    pub source_id: String,
    pub status: HealthEventStatus,
    pub affected_resources: Option<Vec<ResourceKey>>,
    pub region: Region,
    pub start: EpochMillis,
    pub end: Option<EpochMillis>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledChange(admission::RetainedChange);

impl ScheduledChange {
    pub fn new(input: ScheduledChangeInput) -> Result<Self, HealthEvidenceError> {
        let ScheduledChangeInput {
            event_arn,
            source_id,
            status,
            affected_resources,
            region,
            start,
            end,
        } = input;
        let change = timestamp::retain_typed_timestamps(
            timestamp::ChangeMetadata {
                arn: event_arn,
                source: source_id,
                status: (status, HealthEventDelivery::default()),
                region,
                targets: affected_resources,
            },
            start,
            end,
        )
        .map_err(timestamp_rejection)?;
        Self::admit_typed_result(change)
    }

    fn admit_typed_result(
        mut change: admission::RetainedChange,
    ) -> Result<Self, HealthEvidenceError> {
        validate_event_arn(&change.arn)?;
        validate_source(&change.source)?;
        admission::validate_scheduled_change(&change)?;
        change.targets = change.targets.map(compact_targets).transpose()?;
        change.arn = compact_text(change.arn)?;
        change.source = compact_text(change.source)?;
        Ok(Self(change))
    }

    #[must_use]
    pub fn event_arn(&self) -> &str {
        &self.0.arn
    }

    #[must_use]
    pub fn source_id(&self) -> &str {
        &self.0.source
    }

    #[must_use]
    pub fn category(&self) -> HealthEventCategory {
        HealthEventCategory::ScheduledChange
    }

    #[must_use]
    pub fn status(&self) -> HealthEventStatus {
        self.0.status.0
    }

    #[must_use]
    pub fn with_delivery(mut self, delivery: HealthEventDelivery) -> Self {
        self.0.status.1 = delivery;
        self
    }

    #[must_use]
    pub fn delivery(&self) -> HealthEventDelivery {
        self.0.status.1
    }

    #[must_use]
    pub fn affected_resources(&self) -> Option<&[ResourceKey]> {
        self.0.targets.as_deref()
    }

    #[must_use]
    pub fn region(&self) -> &Region {
        &self.0.region
    }

    #[must_use]
    pub fn start(&self) -> EpochMillis {
        self.0.start
    }

    #[must_use]
    pub fn end(&self) -> Option<EpochMillis> {
        self.0.end
    }
}

fn compact_text(text: String) -> Result<String, HealthEvidenceError> {
    if text.capacity() == text.len() {
        return Ok(text);
    }
    let mut compact = String::new();
    compact
        .try_reserve_exact(text.len())
        .map_err(|_| HealthEvidenceError::Allocation)?;
    compact.push_str(&text);
    Ok(compact)
}

fn compact_targets(mut targets: Vec<ResourceKey>) -> Result<Vec<ResourceKey>, HealthEvidenceError> {
    if targets.capacity() == targets.len() {
        return Ok(targets);
    }
    let mut compact = crate::try_vec_exact(targets.len(), HealthEvidenceError::Allocation)?;
    compact.append(&mut targets);
    Ok(compact)
}

pub const MAX_EVENT_ARN_BYTES: usize = 1600;
pub const MAX_AFFECTED_RESOURCES: usize = 4096;
pub const MAX_HEALTH_BATCH_RECORDS: usize = 4096;
pub use self::admission::MAX_HEALTH_EVENT_EVIDENCE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampField {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum HealthEvidenceError {
    #[error("AWS Health page number must be between one and the reported total")]
    InvalidPage,
    #[error("scheduled-change event identity cannot be empty")]
    EmptyEventArn,
    #[error("scheduled-change event identity exceeds {MAX_EVENT_ARN_BYTES} bytes")]
    EventArnTooLong,
    #[error("scheduled-change event identity is not a valid AWS Health event ARN")]
    InvalidEventArn,
    #[error("scheduled-change event has more than {MAX_AFFECTED_RESOURCES} affected resources")]
    TooManyAffectedResources,
    #[error("scheduled-change retained evidence exceeds {MAX_HEALTH_EVENT_EVIDENCE_BYTES} bytes")]
    TooManyAffectedResourceBytes,
    #[error("scheduled-change event evidence exceeds its retained byte limit")]
    TooManyEventEvidenceBytes,
    #[error("scheduled-change batch has more than {MAX_HEALTH_BATCH_RECORDS} records")]
    TooManyBatchRecords,
    #[error("scheduled-change batch has more than {MAX_HEALTH_BATCH_TARGETS} affected resources")]
    TooManyBatchTargets,
    #[error(
        "scheduled-change batch retained evidence exceeds {MAX_HEALTH_BATCH_EVIDENCE_BYTES} bytes"
    )]
    TooManyBatchEvidenceBytes,
    #[error("scheduled-change batch result allocation failed")]
    BatchAllocation,
    #[error("scheduled-change evidence retention allocation failed")]
    Allocation,
    #[error("scheduled-change affected resources have already been supplied")]
    AffectedResourcesAlreadySet,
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
    validate_event_arn(&input.event_arn)?;
    validate_source(&input.source_id)?;
    admission::validate_record(&input)?;
    parse_health_change_after_admission(input).map(Some)
}

fn parse_health_change_after_admission(
    input: HealthEventRecord,
) -> Result<ScheduledChange, HealthEvidenceError> {
    let change = timestamp::retain_wire_timestamps(
        timestamp::ChangeMetadata {
            arn: input.event_arn,
            source: input.source_id,
            status: (input.status, input.delivery),
            region: input.region,
            targets: input.affected_resources,
        },
        &input.start,
        input.end.as_deref(),
    )
    .map_err(timestamp_rejection)?;
    ScheduledChange::admit_typed_result(change)
}

fn timestamp_rejection(
    rejection: decision::TimestampRejection<super::instant::InstantError>,
) -> HealthEvidenceError {
    match rejection {
        decision::TimestampRejection::InvalidStart(_) => {
            HealthEvidenceError::InvalidTimestamp(TimestampField::Start)
        }
        decision::TimestampRejection::InvalidEnd(_) => {
            HealthEvidenceError::InvalidTimestamp(TimestampField::End)
        }
        decision::TimestampRejection::ReversedInterval => HealthEvidenceError::ReversedInterval,
    }
}

pub fn parse_health_batch(
    records: impl IntoIterator<Item = HealthEventRecord>,
) -> Result<Vec<ScheduledChange>, HealthEvidenceError> {
    parse_health_batch_report(records).map_err(|error| error.source)
}

#[cfg(kani)]
mod verification;

#[cfg(kani)]
mod parser_verification {
    use inventory_core::inventory::{EpochMillis, Region};

    use super::{
        HealthEventCategory, HealthEventRecord, HealthEventRecordInput, HealthEventStatus,
        HealthEvidenceError, TimestampField, parse_health_change,
    };

    #[kani::proof]
    #[kani::unwind(128)]
    fn real_parser_preserves_exact_millis_or_identifies_invalid_field() {
        const ARN: &str = "arn:aws:health:us-west-2::event/EC2/MAINTENANCE/abc";
        let bad_start: bool = kani::any();
        let bad_end: Option<bool> = kani::any();
        let start = if bad_start {
            "2031-04-05T14:00:00.1250000001+02:00"
        } else {
            "2031-04-05T14:00:00.1250000000+02:00"
        };
        let end = bad_end.map(|invalid| {
            if invalid {
                "2031-02-30T12:00:00.126Z".to_owned()
            } else {
                "2031-04-05T12:00:00.126Z".to_owned()
            }
        });
        let record = HealthEventRecord::new(HealthEventRecordInput {
            event_arn: ARN.to_owned(),
            source_id: "health:parser-bridge".to_owned(),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            region: Region::Global,
            start: start.to_owned(),
            end,
        });
        let observed = record.and_then(parse_health_change).map(|outcome| {
            outcome.map(|change| {
                assert_eq!(change.event_arn().as_bytes(), ARN.as_bytes());
                assert_eq!(change.affected_resources(), None);
                (change.start().value(), change.end().map(EpochMillis::value))
            })
        });
        let expected = match (bad_start, bad_end) {
            (true, _) => Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start)),
            (false, Some(true)) => Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End)),
            (false, Some(false)) => Ok(Some((1_933_156_800_125, Some(1_933_156_800_126)))),
            (false, None) => Ok(Some((1_933_156_800_125, None))),
        };
        assert_eq!(observed, expected);
        kani::cover!(!bad_start && bad_end == Some(false) && observed.is_ok());
        kani::cover!(!bad_start && bad_end.is_none() && observed.is_ok());
        kani::cover!(bad_start && bad_end == Some(true) && observed.is_err());
        kani::cover!(!bad_start && bad_end == Some(true) && observed.is_err());
    }
}

#[cfg(test)]
mod tests;
