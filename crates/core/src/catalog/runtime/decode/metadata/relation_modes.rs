use super::{
    RuntimeCatalogError, choose, integer, list, map, only_fields, optional_choose, selected_path,
    text,
};
use crate::{
    catalog::runtime::{
        JsonDocKind, JsonDocPlan, RelationGuard, RelationPathMode, RelationSource, RelationTargetMode, RelationshipPlan,
    },
    inventory::Kind,
    record::{FieldId, MapRef, ValueRef},
};

const SOURCES: [(i64, RelationSource); 2] = [
    (0, RelationSource::SelectedOutput),
    (1, RelationSource::Request),
];

const PATH_MODES: [(i64, RelationPathMode); 3] = [
    (0, RelationPathMode::Fields),
    (1, RelationPathMode::RootText),
    (2, RelationPathMode::JsonDoc),
];

const TARGET_MODES: [(i64, RelationTargetMode); 5] = [
    (0, RelationTargetMode::SelectedFields),
    (1, RelationTargetMode::SelectedRootText),
    (2, RelationTargetMode::BoundContextFields),
    (3, RelationTargetMode::BoundContextRootText),
    (4, RelationTargetMode::CanonicalId),
];

pub(super) fn source_mode(fields: MapRef<'_>) -> Result<RelationPathMode, RuntimeCatalogError> {
    optional_choose(fields, 11, RelationPathMode::Fields, &PATH_MODES)
}

pub(super) fn json_doc(fields: MapRef<'_>) -> Result<Option<JsonDocPlan>, RuntimeCatalogError> {
    if fields.get_field(FieldId::new(15)?)?.is_none() {
        return Ok(None);
    }
    let kind = match integer(fields, 15)? {
        0 => JsonDocKind::RedrivePolicy,
        1 => JsonDocKind::StateMachineDefinition,
        _ => return Err(RuntimeCatalogError::Capability),
    };
    Ok(Some(JsonDocPlan {
        kind,
        target_kind: Kind::parse(&text(fields, 3)?)?,
        target_path: selected_path(list(fields, 4)?)?,
        relation: crate::inventory::Relation::parse(&text(fields, 5)?)?,
        scope: super::relations::scope(fields)?,
    }))
}

pub(super) fn target_mode(fields: MapRef<'_>) -> Result<RelationTargetMode, RuntimeCatalogError> {
    match fields.get_field(FieldId::new(12)?)? {
        None => Ok(if selected_path(list(fields, 4)?)?.is_empty() {
            RelationTargetMode::SelectedRootText
        } else {
            RelationTargetMode::SelectedFields
        }),
        Some(ValueRef::Int(value)) => choose(value, &TARGET_MODES),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn guard(fields: MapRef<'_>) -> Result<Option<RelationGuard>, RuntimeCatalogError> {
    let Some(value) = fields.get_field(FieldId::new(13)?)? else {
        return Ok(None);
    };
    let resolved_fields = map(&value)?;
    only_fields(resolved_fields, &[1, 2, 3, 4])?;
    let source = choose(integer(resolved_fields, 1)?, &SOURCES)?;
    let path_mode = choose(integer(resolved_fields, 2)?, &PATH_MODES)?;
    let path = selected_path(list(resolved_fields, 3)?)?;
    if path.is_empty() != (path_mode == RelationPathMode::RootText) {
        return Err(RuntimeCatalogError::Capability);
    }
    let equals = text(resolved_fields, 4)?;
    if equals.is_empty() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(Some(RelationGuard {
        source,
        path_mode,
        path,
        equals,
    }))
}

pub(super) fn validate(relation: &RelationshipPlan) -> Result<(), RuntimeCatalogError> {
    if relation.source_path.is_empty() != (relation.source_path_mode == RelationPathMode::RootText)
        || relation.target_path.is_empty()
            != matches!(
                relation.target_mode,
                RelationTargetMode::SelectedRootText
                    | RelationTargetMode::BoundContextRootText
                    | RelationTargetMode::CanonicalId
            )
    {
        return Err(RuntimeCatalogError::Capability);
    }
    if relation.source_path_mode == RelationPathMode::JsonDoc && relation.json_doc.is_none() {
        return Err(RuntimeCatalogError::Capability);
    }
    if relation.source_path_mode != RelationPathMode::JsonDoc && relation.json_doc.is_some() {
        return Err(RuntimeCatalogError::Capability);
    }
    if relation.source == RelationSource::Parent
        && (relation.target_mode != RelationTargetMode::CanonicalId
            || relation.source_path_mode != RelationPathMode::RootText
            || !relation.source_path.is_empty()
            || relation.guard.is_some()
            || !relation.components.is_empty())
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

pub(super) fn components(
    fields: MapRef<'_>,
) -> Result<Box<[crate::catalog::runtime::RelationshipComponentPlan]>, RuntimeCatalogError> {
    let Some(value) = fields.get_field(FieldId::new(14)?)? else {
        return Ok(Box::new([]));
    };
    let ValueRef::List(values) = value else {
        return Err(RuntimeCatalogError::Capability);
    };
    super::bounded(values, component, 7).map(Vec::into_boxed_slice)
}

fn component(
    value: &ValueRef<'_>,
) -> Result<crate::catalog::runtime::RelationshipComponentPlan, RuntimeCatalogError> {
    use crate::catalog::runtime::RelationshipComponentPlan;
    let fields = map(value)?;
    only_fields(fields, &[1, 2, 3, 4, 5])?;
    let source = choose(integer(fields, 1)?, &SOURCES)?;
    let source_path = selected_path(list(fields, 2)?)?;
    let source_path_mode = choose(integer(fields, 3)?, &PATH_MODES)?;
    let target_path = selected_path(list(fields, 4)?)?;
    let target_mode = choose(integer(fields, 5)?, &TARGET_MODES)?;
    if source_path.is_empty() != (source_path_mode == RelationPathMode::RootText)
        || target_path.is_empty()
            != matches!(
                target_mode,
                RelationTargetMode::SelectedRootText
                    | RelationTargetMode::BoundContextRootText
                    | RelationTargetMode::CanonicalId
            )
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(RelationshipComponentPlan {
        source,
        source_path,
        source_path_mode,
        target_mode,
        target_path,
    })
}
