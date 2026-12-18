use super::admission::BatchBudget;
use super::{HealthEventRecord, HealthEvidenceError, MAX_HEALTH_BATCH_RECORDS, ScheduledChange};
use thiserror::Error;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthBatchStage {
    RecordAdmission,
    EventArn,
    Source,
    AffectedResources,
    EvidenceBudget,
    Timestamp,
    Interval,
    Retention,
    BatchBudget,
    ResultAllocation,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("scheduled-change batch record {record_index} failed at {stage:?}: {source}")]
pub struct HealthBatchError {
    pub record_index: usize,
    pub stage: HealthBatchStage,
    #[source]
    pub source: HealthEvidenceError,
}

pub fn parse_health_batch_report(
    records: impl IntoIterator<Item = HealthEventRecord>,
) -> Result<Vec<ScheduledChange>, HealthBatchError> {
    let mut budget = BatchBudget::default();
    let mut changes = Vec::new();
    for (record_index, record) in records.into_iter().enumerate() {
        if record_index == MAX_HEALTH_BATCH_RECORDS {
            return Err(batch_error(
                record_index,
                HealthBatchStage::RecordAdmission,
                HealthEvidenceError::TooManyBatchRecords,
            ));
        }
        if record.category != super::HealthEventCategory::ScheduledChange {
            continue;
        }
        budget
            .admit(&record)
            .map_err(|source| batch_error(record_index, stage_for_error(source), source))?;
        super::validate_event_arn(&record.event_arn)
            .map_err(|source| batch_error(record_index, stage_for_error(source), source))?;
        super::validate_source(&record.source_id)
            .map_err(|source| batch_error(record_index, stage_for_error(source), source))?;
        let change = super::parse_health_change_after_admission(record)
            .map_err(|source| batch_error(record_index, stage_for_error(source), source))?;
        changes.try_reserve(1).map_err(|_| {
            batch_error(
                record_index,
                HealthBatchStage::ResultAllocation,
                HealthEvidenceError::BatchAllocation,
            )
        })?;
        changes.push(change);
    }
    Ok(changes)
}

fn stage_for_error(error: HealthEvidenceError) -> HealthBatchStage {
    match error {
        HealthEvidenceError::EmptyEventArn
        | HealthEvidenceError::EventArnTooLong
        | HealthEvidenceError::InvalidEventArn => HealthBatchStage::EventArn,
        HealthEvidenceError::InvalidSource => HealthBatchStage::Source,
        HealthEvidenceError::TooManyAffectedResources
        | HealthEvidenceError::TooManyAffectedResourceBytes => HealthBatchStage::AffectedResources,
        HealthEvidenceError::TooManyEventEvidenceBytes => HealthBatchStage::EvidenceBudget,
        HealthEvidenceError::InvalidTimestamp(_) => HealthBatchStage::Timestamp,
        HealthEvidenceError::ReversedInterval => HealthBatchStage::Interval,
        HealthEvidenceError::InvalidPage | HealthEvidenceError::TooManyBatchRecords => {
            HealthBatchStage::RecordAdmission
        }
        HealthEvidenceError::TooManyBatchTargets
        | HealthEvidenceError::TooManyBatchEvidenceBytes => HealthBatchStage::BatchBudget,
        HealthEvidenceError::BatchAllocation => HealthBatchStage::ResultAllocation,
        HealthEvidenceError::Allocation | HealthEvidenceError::AffectedResourcesAlreadySet => {
            HealthBatchStage::Retention
        }
    }
}

fn batch_error(
    record_index: usize,
    stage: HealthBatchStage,
    source: HealthEvidenceError,
) -> HealthBatchError {
    HealthBatchError {
        record_index,
        stage,
        source,
    }
}
