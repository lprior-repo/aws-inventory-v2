use super::{CheckId, Observed, SubjectEvidence, SubjectKind, policy};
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
        CheckId::EmptyEcsCapacityProvider => provider_evidence(root, &fields),
        CheckId::UnreferencedEcrLayerBytes => ecr_evidence(root, &fields),
    }
}

fn provider_evidence(
    root: MapRef<'_>,
    fields: &InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    Ok(SubjectEvidence {
        kind: SubjectKind::EcsCapacityProvider,
        scope_observed: scope_observation(root, fields.scope_observed)?,
        active_instances: optional_int(root, fields.active_instances)?,
        service_references: optional_int(root, fields.service_references)?,
        referenced: Observed::Missing,
        unreferenced_bytes: Observed::Missing,
        observation_window_days: optional_int(root, fields.observation_window_days)?,
        scheduled_scaling: optional_bool(root, fields.scheduled_scaling)?,
        standby: optional_bool(root, fields.standby)?,
    })
}

fn ecr_evidence(
    root: MapRef<'_>,
    fields: &InventoryFields,
) -> Result<SubjectEvidence, InventoryEvidenceError> {
    Ok(SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: scope_observation(root, fields.scope_observed)?,
        active_instances: Observed::Missing,
        service_references: Observed::Missing,
        referenced: optional_bool(root, fields.referenced)?,
        unreferenced_bytes: optional_int(root, fields.unreferenced_bytes)?,
        observation_window_days: Observed::Missing,
        scheduled_scaling: Observed::Missing,
        standby: Observed::Missing,
    })
}

fn scope_observation(
    root: MapRef<'_>,
    field: FieldId,
) -> Result<Observed<bool>, InventoryEvidenceError> {
    match optional_bool(root, field)? {
        Observed::Known(true) => Ok(Observed::Known(true)),
        Observed::Known(false) => Ok(Observed::Partial),
        Observed::Missing | Observed::Partial => Ok(Observed::Missing),
    }
}

fn optional_bool(
    root: MapRef<'_>,
    field: FieldId,
) -> Result<Observed<bool>, InventoryEvidenceError> {
    match root.get_field(field)? {
        None | Some(ValueRef::Null) => Ok(Observed::Missing),
        Some(ValueRef::Bool(value)) => Ok(Observed::Known(value)),
        Some(value) => Err(RecordError::KindMismatch {
            field,
            expected: ValueKind::Bool,
            found: value.kind(),
        }
        .into()),
    }
}

fn optional_int(
    root: MapRef<'_>,
    field: FieldId,
) -> Result<Observed<i128>, InventoryEvidenceError> {
    match root.get_field(field)? {
        None | Some(ValueRef::Null) => Ok(Observed::Missing),
        Some(ValueRef::Int(value)) => Ok(Observed::Known(i128::from(value))),
        Some(value) => Err(RecordError::KindMismatch {
            field,
            expected: ValueKind::Int,
            found: value.kind(),
        }
        .into()),
    }
}
