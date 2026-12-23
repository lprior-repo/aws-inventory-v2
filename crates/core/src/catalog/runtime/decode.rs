mod metadata;
mod owners;
mod plans;
pub(super) use plans::producers;
mod provenance;
mod schemas;
mod services;
pub(super) use provenance::compiled_inputs_sha256;

use super::{CallablePlan, RuntimeCatalogError};
use crate::{
    catalog::Catalog,
    inventory::KindSchema,
    record::{FieldId, ListRef, MapRef, ValueRef},
};
use std::sync::Arc;

pub(super) struct FieldPositions([Option<usize>; 7]);

impl FieldPositions {
    fn read(map: MapRef<'_>) -> Result<Self, RuntimeCatalogError> {
        let mut positions = [None; 7];
        map.field_positions()?.try_for_each(|entry| {
            let (key, position) = entry?;
            if let crate::record::KeyRef::Field(id) = key
                && (1..=7).contains(&id.value())
            {
                let index = usize::try_from(
                    id.value()
                        .checked_sub(1)
                        .ok_or(RuntimeCatalogError::Bounds)?,
                )
                .map_err(|_| RuntimeCatalogError::Bounds)?;
                *positions
                    .get_mut(index)
                    .ok_or(RuntimeCatalogError::Bounds)? = Some(position);
            }
            Ok::<_, RuntimeCatalogError>(())
        })?;
        Ok(Self(positions))
    }

    pub(super) fn value<'a>(
        &self,
        map: MapRef<'a>,
        field: u32,
    ) -> Result<ValueRef<'a>, RuntimeCatalogError> {
        let index = usize::try_from(field.checked_sub(1).ok_or(RuntimeCatalogError::Bounds)?)
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        let position = self
            .0
            .get(index)
            .ok_or(RuntimeCatalogError::Bounds)?
            .ok_or(RuntimeCatalogError::Capability)?;
        map.indexed_value(position)
            .map_err(RuntimeCatalogError::from)
    }
}

pub(crate) struct Decoded<'a> {
    pub(super) services: Arc<[(&'a str, crate::catalog::Service<'a>)]>,
    pub(crate) plans: Vec<CallablePlan<'a>>,
    pub(crate) schemas: Vec<Arc<KindSchema>>,
    pub(crate) name_paths: Vec<super::KindNamePath>,
    pub(crate) relations: Vec<super::RelationshipPlan>,
    pub(crate) coverage: Vec<super::KindCoverage>,
    pub(crate) decisions: Vec<super::ReviewDecision>,
    pub(crate) provenance: super::CatalogSourceProvenance,
}

pub(crate) fn read<'a>(
    bytes: &'a [u8],
    catalog: Catalog<'a>,
) -> Result<Decoded<'a>, RuntimeCatalogError> {
    let root = catalog.root;
    let extension_id = FieldId::new(60_000)?;
    let extension = match root.get_field(extension_id)? {
        Some(ValueRef::Map(value)) => value,
        Some(_) => return Err(RuntimeCatalogError::Capability),
        None => return Err(RuntimeCatalogError::MissingExtension),
    };
    let fields = FieldPositions::read(extension)?;
    let version = integer_value(fields.value(extension, 1)?)?;
    validate_version(version)?;

    let services = services::Services::open(catalog)?;

    let plans = plans::read(version, &services, list_value(fields.value(extension, 2)?)?)?;
    let schema_data = schemas::read(list_value(fields.value(extension, 3)?)?)?;
    let relations = metadata::relations(list_value(fields.value(extension, 4)?)?)?;
    let coverage = metadata::coverage(list_value(fields.value(extension, 5)?)?)?;
    let decisions =
        metadata::decisions(list_value(fields.value(extension, 6)?)?, &plans, &services)?;
    let provenance = provenance::read(map(fields.value(extension, 7)?)?)?;
    provenance::validate_inputs(extension, &fields, &provenance)?;
    provenance::validate_models(bytes, catalog, &provenance)?;
    metadata::only_fields(extension, &[1, 2, 3, 4, 5, 6, 7])?;
    let schemas = schema_data.schemas;
    validate_links(
        &plans,
        &schemas,
        &schema_data.name_paths,
        &relations,
        &coverage,
    )?;
    plans::validate_model_links(
        &plans,
        &schemas,
        &schema_data.name_paths,
        &relations,
        &coverage,
    )?;
    Ok(Decoded {
        services: services.into_views(),
        plans,
        schemas,
        provenance,
        name_paths: schema_data.name_paths,
        relations,
        coverage,
        decisions,
    })
}

fn validate_version(version: i64) -> Result<(), RuntimeCatalogError> {
    if version == super::RUNTIME_METADATA_VERSION || version == super::RUNTIME_METADATA_VERSION - 1
    {
        Ok(())
    } else {
        Err(RuntimeCatalogError::ExtensionVersion(version))
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn catalog_before_filter_binding_version_is_rejected_clearly() {
        assert!(validate_version(super::super::RUNTIME_METADATA_VERSION - 1).is_ok());
        let error = validate_version(7).err();
        assert!(matches!(
            error,
            Some(RuntimeCatalogError::ExtensionVersion(7))
        ));
        assert_eq!(
            error.map(|error| error.to_string()),
            Some("unsupported runtime capability metadata version 7".to_owned())
        );
    }
}

fn validate_links(
    plans: &[CallablePlan<'_>],
    schemas: &[Arc<KindSchema>],
    names: &[super::KindNamePath],
    relations: &[super::RelationshipPlan],
    coverage: &[super::KindCoverage],
) -> Result<(), RuntimeCatalogError> {
    let schema_kinds = schemas
        .iter()
        .map(|schema| schema.kind().as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let mapped_kinds = coverage
        .iter()
        .filter(|entry| entry.mapped)
        .filter_map(|entry| entry.kind.as_ref().map(crate::inventory::Kind::as_str))
        .collect::<std::collections::BTreeSet<_>>();
    if schema_kinds != mapped_kinds {
        return Err(RuntimeCatalogError::Capability);
    }
    if plans
        .iter()
        .any(|plan| !schema_kinds.contains(plan.kind().as_str()))
        || names
            .iter()
            .any(|entry| !schema_kinds.contains(entry.kind.as_str()))
        || relations.iter().any(|entry| {
            !schema_kinds.contains(entry.source_kind.as_str())
                || entry
                    .target_kinds
                    .iter()
                    .any(|kind| !schema_kinds.contains(kind.as_str()))
        })
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

pub(super) fn map(value: ValueRef<'_>) -> Result<MapRef<'_>, RuntimeCatalogError> {
    match value {
        ValueRef::Map(map) => Ok(map),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn list_value(value: ValueRef<'_>) -> Result<ListRef<'_>, RuntimeCatalogError> {
    match value {
        ValueRef::List(list) => Ok(list),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn integer_value(value: ValueRef<'_>) -> Result<i64, RuntimeCatalogError> {
    match value {
        ValueRef::Int(value) => Ok(value),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn text_value(value: ValueRef<'_>) -> Result<String, RuntimeCatalogError> {
    match value {
        ValueRef::Text(value) if !value.is_empty() && value.len() <= 16_384 => Ok(value.to_owned()),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn lookup(map: MapRef<'_>, key: u32) -> Result<ValueRef<'_>, RuntimeCatalogError> {
    let field = FieldId::new(key)?;
    map.get_field(field)?.ok_or(RuntimeCatalogError::Capability)
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn catalog_before_filter_binding_version_is_rejected_clearly() {
        assert!(validate_version(super::super::RUNTIME_METADATA_VERSION - 1).is_ok());
        let error = validate_version(7).err();
        assert!(matches!(
            error,
            Some(RuntimeCatalogError::ExtensionVersion(7))
        ));
        assert_eq!(
            error.map(|error| error.to_string()),
            Some("unsupported runtime capability metadata version 7".to_owned())
        );
    }
}
