use inventory_core::inventory::{EpochMillis, Region, ResourceKey};

use super::decision::ParsedChange;
use super::{
    HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
    MAX_AFFECTED_RESOURCES,
};

#[cfg(test)]
mod tests;

pub const MAX_HEALTH_BATCH_TARGETS: usize = 4096;
pub const MAX_HEALTH_BATCH_EVIDENCE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_HEALTH_EVENT_EVIDENCE_BYTES: usize = 16 * 1024 * 1024;

pub(super) type RetainedChange = ParsedChange<
    String,
    (HealthEventStatus, super::HealthEventDelivery),
    Region,
    Option<Vec<ResourceKey>>,
    EpochMillis,
>;

#[derive(Default)]
pub(super) struct EventBudget {
    targets: usize,
    bytes: usize,
}

impl EventBudget {
    pub(super) fn new(metadata: &EventMetadata) -> Result<Self, HealthEvidenceError> {
        let bytes = metadata_byte_len(metadata)
            .filter(|bytes| *bytes <= MAX_HEALTH_EVENT_EVIDENCE_BYTES)
            .ok_or(HealthEvidenceError::TooManyEventEvidenceBytes)?;
        Ok(Self { targets: 0, bytes })
    }

    pub(super) fn new_parsed(
        ParsedEventMetadata {
            event_arn,
            source_id,
            region,
            start,
            end,
        }: &ParsedEventMetadata,
    ) -> Result<Self, HealthEvidenceError> {
        let metadata = metadata_byte_len(&EventMetadata {
            event_arn,
            source_id,
            region,
            start: None,
            end: None,
        })
        .and_then(|bytes| bytes.checked_add(epoch_millis_len(*start)))
        .and_then(|bytes| match end {
            Some(present_end) => bytes.checked_add(epoch_millis_len(*present_end)),
            None => Some(bytes),
        })
        .filter(|bytes| *bytes <= MAX_HEALTH_EVENT_EVIDENCE_BYTES)
        .ok_or(HealthEvidenceError::TooManyEventEvidenceBytes)?;
        Ok(Self {
            targets: 0,
            bytes: metadata,
        })
    }

    pub(super) fn admit_target(
        &mut self,
        resource: &ResourceKey,
    ) -> Result<(), HealthEvidenceError> {
        let targets = self
            .targets
            .checked_add(1)
            .filter(|targets| *targets <= MAX_AFFECTED_RESOURCES)
            .ok_or(HealthEvidenceError::TooManyAffectedResources)?;
        let bytes = self
            .bytes
            .checked_add(
                resource_byte_len(resource)
                    .ok_or(HealthEvidenceError::TooManyAffectedResourceBytes)?,
            )
            .filter(|bytes| *bytes <= MAX_HEALTH_EVENT_EVIDENCE_BYTES)
            .ok_or(HealthEvidenceError::TooManyAffectedResourceBytes)?;
        self.targets = targets;
        self.bytes = bytes;
        Ok(())
    }

    pub(super) fn admit_targets(
        &mut self,
        resources: &[ResourceKey],
    ) -> Result<(), HealthEvidenceError> {
        let targets = self
            .targets
            .checked_add(resources.len())
            .filter(|targets| *targets <= MAX_AFFECTED_RESOURCES)
            .ok_or(HealthEvidenceError::TooManyAffectedResources)?;
        let added_bytes = resources
            .iter()
            .try_fold(0usize, |total, resource| {
                resource_byte_len(resource)?.checked_add(total)
            })
            .ok_or(HealthEvidenceError::TooManyAffectedResourceBytes)?;
        let bytes = self
            .bytes
            .checked_add(added_bytes)
            .filter(|bytes| *bytes <= MAX_HEALTH_EVENT_EVIDENCE_BYTES)
            .ok_or(HealthEvidenceError::TooManyAffectedResourceBytes)?;
        self.targets = targets;
        self.bytes = bytes;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct BatchBudget {
    targets: usize,
    bytes: usize,
}

impl BatchBudget {
    pub(super) fn admit(&mut self, record: &HealthEventRecord) -> Result<(), HealthEvidenceError> {
        if record.category != HealthEventCategory::ScheduledChange {
            return Ok(());
        }
        let resources = record.affected_resources.as_deref().unwrap_or_default();
        if resources.len() > MAX_AFFECTED_RESOURCES {
            return Err(HealthEvidenceError::TooManyAffectedResources);
        }
        let targets = self
            .targets
            .checked_add(resources.len())
            .filter(|targets| *targets <= MAX_HEALTH_BATCH_TARGETS)
            .ok_or(HealthEvidenceError::TooManyBatchTargets)?;
        let mut event_budget = EventBudget::new(&EventMetadata {
            event_arn: &record.event_arn,
            source_id: &record.source_id,
            region: &record.region,
            start: Some(&record.start),
            end: record.end.as_deref(),
        })?;
        event_budget.admit_targets(resources)?;
        let event_bytes = event_budget.bytes;
        let bytes = self
            .bytes
            .checked_add(event_bytes)
            .filter(|bytes| *bytes <= MAX_HEALTH_BATCH_EVIDENCE_BYTES)
            .ok_or(HealthEvidenceError::TooManyBatchEvidenceBytes)?;
        self.targets = targets;
        self.bytes = bytes;
        Ok(())
    }
}

pub(super) fn validate_record(record: &HealthEventRecord) -> Result<(), HealthEvidenceError> {
    let mut budget = EventBudget::new(&EventMetadata {
        event_arn: &record.event_arn,
        source_id: &record.source_id,
        region: &record.region,
        start: Some(&record.start),
        end: record.end.as_deref(),
    })?;
    if let Some(present_resources) = record.affected_resources.as_deref() {
        budget.admit_targets(present_resources)?;
    }
    Ok(())
}

pub(super) fn validate_scheduled_change(
    change: &RetainedChange,
) -> Result<(), HealthEvidenceError> {
    let mut budget = EventBudget::new_parsed(&ParsedEventMetadata {
        event_arn: &change.arn,
        source_id: &change.source,
        region: &change.region,
        start: change.start.value(),
        end: change.end.map(EpochMillis::value),
    })?;
    if let Some(present_resources) = change.targets.as_deref() {
        budget.admit_targets(present_resources)?;
    }
    Ok(())
}

fn epoch_millis_len(value: i64) -> usize {
    let magnitude = value.unsigned_abs();
    let exponent = magnitude.checked_ilog10().unwrap_or(0);
    usize::try_from(exponent)
        .unwrap_or(0)
        .saturating_add(1)
        .saturating_add(usize::from(value.is_negative()))
}

pub(super) struct EventMetadata<'a> {
    pub(super) event_arn: &'a str,
    pub(super) source_id: &'a str,
    pub(super) region: &'a Region,
    pub(super) start: Option<&'a str>,
    pub(super) end: Option<&'a str>,
}

pub(super) struct ParsedEventMetadata<'a> {
    pub(super) event_arn: &'a str,
    pub(super) source_id: &'a str,
    pub(super) region: &'a Region,
    pub(super) start: i64,
    pub(super) end: Option<i64>,
}

fn metadata_byte_len(metadata: &EventMetadata<'_>) -> Option<usize> {
    [
        Some(metadata.event_arn),
        Some(metadata.source_id),
        Some(metadata.region.as_str()),
        metadata.start,
        metadata.end,
    ]
    .into_iter()
    .flatten()
    .try_fold(0usize, |total, value| total.checked_add(value.len()))
}

fn resource_byte_len(resource: &ResourceKey) -> Option<usize> {
    [
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    ]
    .into_iter()
    .try_fold(0usize, |total, value| total.checked_add(value.len()))
}

#[cfg(test)]
mod retained_storage_tests {
    use super::super::{
        HealthEventRecordInput, ScheduledChange, ScheduledChangeInput, parse_health_batch_report,
    };
    use super::{
        EpochMillis, HealthEventCategory, HealthEventRecord, HealthEventStatus,
        MAX_AFFECTED_RESOURCES, MAX_HEALTH_EVENT_EVIDENCE_BYTES, Region, ResourceKey,
    };
    use inventory_core::inventory::{AccountId, Kind, ResourceId};

    const ARN: &str = "arn:aws:health:us-west-2::event/EC2/MAINTENANCE/abc";
    const START: &str = "2031-04-05T12:00:00Z";
    const SOURCE: &str = "s";

    fn oversized_string(value: &str) -> String {
        let mut text = String::with_capacity(MAX_HEALTH_EVENT_EVIDENCE_BYTES + 1);
        text.push_str(value);
        text
    }

    fn assert_compact_text(text: String, expected: &str) {
        assert_eq!(text, expected);
        assert_eq!(text.capacity(), expected.len());
    }

    #[test]
    fn batch_output_discards_spare_identity_and_source_capacity() {
        let record = HealthEventRecord::new(HealthEventRecordInput {
            event_arn: oversized_string(ARN),
            source_id: oversized_string(SOURCE),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            region: Region::Global,
            start: START.to_owned(),
            end: None,
        })
        .expect("valid record with small evidence payload")
        .try_with_affected_resources(std::iter::repeat_with(singleton_target).take(2_049))
        .expect("targets fit the record budget");
        let [change]: [ScheduledChange; 1] = parse_health_batch_report([record])
            .expect("only the evidence payload counts toward admission")
            .try_into()
            .expect("one scheduled record retained");

        assert_compact_text(change.0.arn, ARN);
        assert_compact_text(change.0.source, SOURCE);
        let targets = change.0.targets.expect("parsed targets");
        assert_eq!(targets.len(), 2_049);
        let expected = singleton_target();
        assert!(targets.iter().all(|target| *target == expected));
        assert_eq!(targets.capacity(), targets.len());
    }

    fn singleton_target() -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("valid account"),
            region: Region::Global,
            kind: Kind::parse("AWS::Test::Node").expect("valid kind"),
            id: ResourceId::parse("node").expect("valid resource id"),
        }
    }

    #[test]
    fn direct_change_discards_spare_source_capacity_and_target_slots() {
        let target = singleton_target();
        let mut targets = Vec::with_capacity(MAX_AFFECTED_RESOURCES + 1);
        targets.push(target.clone());
        let change = ScheduledChange::new(ScheduledChangeInput {
            event_arn: ARN.to_owned(),
            source_id: oversized_string(SOURCE),
            status: HealthEventStatus::Scheduled,
            affected_resources: Some(targets),
            region: Region::Global,
            start: EpochMillis::new(1_933_156_800_000).expect("valid start"),
            end: None,
        })
        .expect("one target fits even when the caller reserved too many slots");

        assert_compact_text(change.0.source, SOURCE);
        let next_targets = change.0.targets.expect("one explicit target");
        assert_eq!(next_targets.as_slice(), &[target]);
        assert_eq!(next_targets.capacity(), 1);
    }
}
