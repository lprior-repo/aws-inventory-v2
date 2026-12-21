use super::{CheckId, SubjectEvidence, SubjectKind, policy};
use inventory_core::{
    inventory::ResourceKey,
    record::{FieldId, MapRef, RecordError, RecordRead, ValueKind, ValueRef},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryFields {
    pub scope_observed: FieldId,
    pub associated_clusters: FieldId,
    pub running_tasks: FieldId,
    pub provider_referenced: FieldId,
    pub unreferenced_bytes: FieldId,
    pub unreferenced_age_ms: FieldId,
    pub retention_governed: FieldId,
    pub protected: FieldId,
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
        associated_clusters: optional_int(root, fields.associated_clusters)?,
        running_tasks: optional_int(root, fields.running_tasks)?,
        provider_referenced: optional_bool(root, fields.provider_referenced)?,
        unreferenced_bytes: None,
        unreferenced_age_ms: None,
        retention_governed: None,
        protected: None,
    })
}

fn ecr_evidence(
    root: MapRef<'_>,
    fields: InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    Ok(SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: optional_bool(root, fields.scope_observed)?,
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: optional_int(root, fields.unreferenced_bytes)?,
        unreferenced_age_ms: optional_int(root, fields.unreferenced_age_ms)?,
        retention_governed: optional_bool(root, fields.retention_governed)?,
        protected: optional_bool(root, fields.protected)?,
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
