use super::{CheckId, SubjectEvidence, SubjectKind, policy};
use inventory_core::{
    inventory::ResourceKey,
    record::{FieldId, MapRef, RecordError, RecordRead, ValueKind, ValueRef},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryFields {
    pub scope_observed: FieldId,
    pub active_instances: FieldId,
    pub service_references: FieldId,
    pub referenced: FieldId,
    pub unreferenced_bytes: FieldId,
    pub observation_window_days: FieldId,
    pub scheduled_scaling: FieldId,
    pub standby: FieldId,
}

#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum InventoryEvidenceError {
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error("inventory resource kind does not match the Containers check")]
    ResourceKindMismatch,
}

pub fn evidence_from_inventory(
    check: CheckId,
    resource: &ResourceKey,
    record: &(impl RecordRead + ?Sized),
    fields: InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    if resource.kind.as_str() != policy(check).resource_kind {
        return Err(InventoryEvidenceError::ResourceKindMismatch);
    }
    let root = record.root();
    match check {
        CheckId::EmptyEcsCapacityProvider => provider_evidence(root, fields),
        CheckId::UnreferencedEcrLayerBytes => ecr_evidence(root, fields),
    }
}

fn provider_evidence(
    root: MapRef<'_>,
    fields: InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    Ok(SubjectEvidence {
        kind: SubjectKind::EcsCapacityProvider,
        scope_observed: optional_bool(root, fields.scope_observed)?,
        active_instances: optional_int(root, fields.active_instances)?,
        service_references: optional_int(root, fields.service_references)?,
        referenced: None,
        unreferenced_bytes: None,
        observation_window_days: optional_int(root, fields.observation_window_days)?,
        scheduled_scaling: optional_bool(root, fields.scheduled_scaling)?,
        standby: optional_bool(root, fields.standby)?,
    })
}

fn ecr_evidence(
    root: MapRef<'_>,
    fields: InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    Ok(SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: optional_bool(root, fields.scope_observed)?,
        active_instances: None,
        service_references: None,
        referenced: optional_bool(root, fields.referenced)?,
        unreferenced_bytes: optional_int(root, fields.unreferenced_bytes)?,
        observation_window_days: None,
        scheduled_scaling: None,
        standby: None,
    })
}

fn optional_bool(root: MapRef<'_>, field: FieldId) -> Result<Option<bool>, InventoryEvidenceError> {
    match root.get_field(field)? {
        None | Some(ValueRef::Null) => Ok(None),
        Some(ValueRef::Bool(value)) => Ok(Some(value)),
        Some(value) => Err(RecordError::KindMismatch {
            field,
            expected: ValueKind::Bool,
            found: value.kind(),
        }
        .into()),
    }
}

fn optional_int(root: MapRef<'_>, field: FieldId) -> Result<Option<i128>, InventoryEvidenceError> {
    match root.get_field(field)? {
        None | Some(ValueRef::Null) => Ok(None),
        Some(ValueRef::Int(value)) => Ok(Some(i128::from(value))),
        Some(value) => Err(RecordError::KindMismatch {
            field,
            expected: ValueKind::Int,
            found: value.kind(),
        }
        .into()),
    }
}
