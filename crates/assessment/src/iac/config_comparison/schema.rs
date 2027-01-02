use crate::iac::declared_config::{DeclaredPropertyValue, DeclaredValue};
use inventory_core::catalog::runtime::{ResourceProjectionPlan, RuntimeCatalog};
use inventory_core::inventory::ScalarType;
use inventory_core::record::{FieldId, MapRef, RecordError, ValueRef};

pub(super) fn catalog_projection_protects_property(
    catalog: &RuntimeCatalog<'_>,
    kind: &inventory_core::inventory::Kind,
    property: &str,
) -> bool {
    catalog
        .plans()
        .iter()
        .flat_map(|plan| plan.resource_emissions().iter())
        .any(|emission| {
            emission.emits_kind(kind)
                && emission.projection().is_some_and(|projection| {
                    projection_protects_property(catalog, projection, property)
                })
        })
}

fn projection_protects_property(
    catalog: &RuntimeCatalog<'_>,
    projection: &ResourceProjectionPlan,
    property: &str,
) -> bool {
    let (path, map_key) = match projection {
        ResourceProjectionPlan::IamTrustSummary { path }
        | ResourceProjectionPlan::SensitiveDigest { path } => (path.as_ref(), None),
        ResourceProjectionPlan::SensitiveMapDigest { path, key } => {
            (path.as_ref(), Some(key.as_str()))
        }
    };
    property_matches_path(catalog, path, property, map_key)
}

fn property_matches_path(
    catalog: &RuntimeCatalog<'_>,
    path: &[FieldId],
    property: &str,
    map_key: Option<&str>,
) -> bool {
    let mut names = property.split('.').map(str::trim);
    if !path
        .iter()
        .all(|field| catalog.catalog().field_name(*field).ok() == names.next())
    {
        return false;
    }
    match map_key {
        Some(key) => names.next() == Some(key) && names.next().is_none(),
        None => names.next().is_none(),
    }
}

pub(super) fn documented_path<'a>(
    catalog: &'a RuntimeCatalog<'_>,
    kind: &str,
    property: &str,
) -> Option<(&'a [FieldId], ScalarType)> {
    let schema = catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == kind)?;
    for column in schema.columns() {
        if column.path().is_empty() {
            continue;
        }
        if column_matches_path(catalog, column.path(), property) {
            return Some((column.path(), column.scalar()));
        }
    }
    None
}

fn column_matches_path(
    catalog: &RuntimeCatalog<'_>,
    field_path: &[FieldId],
    property: &str,
) -> bool {
    let mut names = property.split('.').map(str::trim);
    for field in field_path {
        let Some(name) = names.next() else {
            return false;
        };
        if catalog.catalog().field_name(*field).ok() != Some(name) {
            return false;
        }
    }
    names.next().is_none()
}

pub(super) fn schema_compatible(declared: &DeclaredPropertyValue<'_>, scalar: ScalarType) -> bool {
    matches!(
        (declared, scalar),
        (
            DeclaredPropertyValue::Unknown(_) | DeclaredPropertyValue::Absent,
            _
        ) | (
            DeclaredPropertyValue::Known(DeclaredValue::Sensitive | DeclaredValue::SensitiveNull),
            _
        ) | (
            DeclaredPropertyValue::Known(DeclaredValue::Boolean(_)),
            ScalarType::Bool
        ) | (
            DeclaredPropertyValue::Known(DeclaredValue::String(_)),
            ScalarType::Text
        ) | (
            DeclaredPropertyValue::Known(DeclaredValue::Number(_)),
            ScalarType::Integer | ScalarType::Real
        )
    )
}

pub(super) fn lookup_property<'a>(
    mut map: MapRef<'a>,
    path: &[FieldId],
) -> Result<Option<ValueRef<'a>>, RecordError> {
    let Some((last, parents)) = path.split_last() else {
        return Ok(None);
    };
    for field in parents {
        let Some(ValueRef::Map(nested)) = map.get_field(*field)? else {
            return Ok(None);
        };
        map = nested;
    }
    map.get_field(*last)
}
