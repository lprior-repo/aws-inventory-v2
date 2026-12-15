mod identity;
mod validation;
use super::metadata::IndexedFields;
use super::{RuntimeCatalogError, metadata};
use crate::{
    catalog::runtime::{
        BindingSource, ContextProjectionPlan, ContextSource, Emission, ItemPlan, SelectionKind,
    },
    record::{FieldId, MapRef, ValueRef},
};
pub(super) use identity::read as identity;
pub(super) use validation::{validate_identity, validate_item, validate_projection};

pub(super) fn item(version: i64, fields: MapRef<'_>) -> Result<ItemPlan, RuntimeCatalogError> {
    let tag = metadata::integer(fields, 1)?;
    if tag <= 1 || tag == 8 {
        return super::item_plan(version, fields);
    }
    metadata::only_fields(fields, &[1, 2])?;
    let kind = match tag {
        2 => SelectionKind::MapEntries,
        3 => SelectionKind::MapKeys,
        4 => SelectionKind::MapValues,
        5 => SelectionKind::List,
        6 => SelectionKind::Structure,
        7 => SelectionKind::Scalar,
        _ => return Err(RuntimeCatalogError::Capability),
    };
    Ok(ItemPlan::Select {
        path: metadata::selected_path(metadata::list(fields, 2)?)?,
        kind,
    })
}

pub(super) fn emission(fields: &IndexedFields<'_, 27>) -> Result<Emission, RuntimeCatalogError> {
    match fields.get(19)? {
        None | Some(ValueRef::Int(0)) => Ok(Emission::EmitMetadata),
        Some(ValueRef::Int(1)) => Ok(Emission::DiscoveryOnly),
        Some(ValueRef::Int(2)) => Ok(Emission::WorkOnly),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn projection(
    fields: &IndexedFields<'_, 27>,
) -> Result<ContextProjectionPlan, RuntimeCatalogError> {
    let Some(value) = fields.get(20)? else {
        return Ok(ContextProjectionPlan::default());
    };
    let map = super::map(value)?;
    metadata::only_fields(map, &[1, 2, 3])?;
    Ok(ContextProjectionPlan {
        selected: paths(map, 1)?,
        response: paths(map, 2)?,
        request: paths(map, 3)?,
    })
}

fn paths(map: MapRef<'_>, field: u32) -> Result<Box<[Box<[FieldId]>]>, RuntimeCatalogError> {
    metadata::bounded(
        metadata::list(map, field)?,
        |value| metadata::selected_path(super::super::list_value(value)?),
        256,
    )
    .map(Vec::into_boxed_slice)
}

pub(super) fn binding(fields: MapRef<'_>) -> Result<BindingSource, RuntimeCatalogError> {
    metadata::only_fields(fields, &[1, 2, 3, 4, 5])?;
    let source = source(metadata::integer(fields, 2)?)?;
    let service = metadata::text(fields, 3)?;
    let operation = metadata::text(fields, 4)?;
    crate::inventory::ServiceId::parse(&service)?;
    crate::inventory::OperationId::parse(&operation)?;
    Ok(BindingSource::Context {
        service: service.into_boxed_str(),
        operation: operation.into_boxed_str(),
        source,
        path: metadata::selected_path(metadata::list(fields, 5)?)?,
    })
}

pub(super) fn source(tag: i64) -> Result<ContextSource, RuntimeCatalogError> {
    match tag {
        5 => Ok(ContextSource::SelectedItem),
        6 => Ok(ContextSource::Response),
        7 => Ok(ContextSource::Request),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn transformed(fields: MapRef<'_>) -> Result<BindingSource, RuntimeCatalogError> {
    metadata::only_fields(fields, &[1, 2, 3, 4])?;
    let value = metadata::field(fields, 3)?;
    let inner = super::map(value)?;
    if !matches!(metadata::integer(inner, 2)?, 4..=8) {
        return Err(RuntimeCatalogError::Capability);
    }
    let nested = super::binding(value)?;
    if nested.path != metadata::id_path(metadata::list(fields, 1)?)? {
        return Err(RuntimeCatalogError::Capability);
    }
    let prefix = metadata::text(fields, 4)?;
    if prefix.is_empty() || prefix.len() > 256 || prefix.chars().any(char::is_control) {
        return Err(RuntimeCatalogError::Bounds);
    }
    Ok(BindingSource::Transformed {
        source: Box::new(nested.source),
        transform: crate::catalog::runtime::BindingTransform::StripPrefix(prefix.into_boxed_str()),
    })
}

pub(super) fn filter_transformed(fields: MapRef<'_>) -> Result<BindingSource, RuntimeCatalogError> {
    metadata::only_fields(fields, &[1, 2, 3, 4, 5, 6])?;
    let value = metadata::field(fields, 3)?;
    let inner = super::map(value)?;
    if !matches!(metadata::integer(inner, 2)?, 4..=8) {
        return Err(RuntimeCatalogError::Capability);
    }
    let nested = super::binding(value)?;
    if nested.path != metadata::id_path(metadata::list(fields, 1)?)? {
        return Err(RuntimeCatalogError::Capability);
    }
    let name = metadata::text(fields, 4)?;
    if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
        return Err(RuntimeCatalogError::Bounds);
    }
    let name_field = field_id(fields, 5)?;
    let values_field = field_id(fields, 6)?;
    Ok(BindingSource::Transformed {
        source: Box::new(nested.source),
        transform: crate::catalog::runtime::BindingTransform::FilterList {
            name: name.into_boxed_str(),
            name_field,
            values_field,
        },
    })
}

fn field_id(fields: MapRef<'_>, field: u32) -> Result<crate::record::FieldId, RuntimeCatalogError> {
    let value = metadata::integer(fields, field)?;
    let value = u32::try_from(value).map_err(|_| RuntimeCatalogError::Bounds)?;
    crate::record::FieldId::new(value).map_err(Into::into)
}

pub(super) fn url_binding(fields: MapRef<'_>) -> Result<BindingSource, RuntimeCatalogError> {
    metadata::only_fields(fields, &[1, 2, 3, 4, 5, 6])?;
    let service = metadata::text(fields, 3)?;
    let operation = metadata::text(fields, 4)?;
    crate::inventory::ServiceId::parse(&service)?;
    crate::inventory::OperationId::parse(&operation)?;
    let resource_kind = match metadata::integer(fields, 6)? {
        0 => crate::catalog::runtime::UrlResourceKind::SqsQueue,
        _ => return Err(RuntimeCatalogError::Capability),
    };
    Ok(BindingSource::OperationUrl {
        service: service.into_boxed_str(),
        operation: operation.into_boxed_str(),
        path: metadata::selected_path(metadata::list(fields, 5)?)?,
        resource_kind,
    })
}

pub(super) fn arn_kind(
    tag: i64,
) -> Result<crate::catalog::runtime::ArnResourceKind, RuntimeCatalogError> {
    use crate::catalog::runtime::ArnResourceKind;
    match tag {
        0 => Ok(ArnResourceKind::SnsSubscription),
        1 => Ok(ArnResourceKind::SqsQueue),
        2 => Ok(ArnResourceKind::SnsTopic),
        _ => Err(RuntimeCatalogError::Capability),
    }
}
#[cfg(test)]
mod filter_decode_tests {
    use super::*;
    use crate::record::{FieldId, Key, Record, Value};
    use std::collections::BTreeMap;

    #[test]
    fn filter_member_field_ids_reject_negative_catalog_values()
    -> Result<(), Box<dyn std::error::Error>> {
        let field = FieldId::new(5)?;
        let value = Value::Map(BTreeMap::from([(Key::Field(field), Value::Int(-1))]));
        let record = Record::encode(&value)?;
        assert!(matches!(
            field_id(record.root(), 5),
            Err(RuntimeCatalogError::Bounds)
        ));
        Ok(())
    }
}
