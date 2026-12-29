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

    let provenance = provenance::read(map(fields.value(extension, 7)?)?)?;
    let plans_list = list_value(fields.value(extension, 2)?)?;
    let schemas_list = list_value(fields.value(extension, 3)?)?;
    let relations_list = list_value(fields.value(extension, 4)?)?;
    let coverage_list = list_value(fields.value(extension, 5)?)?;
    let decisions_list = list_value(fields.value(extension, 6)?)?;
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
    let (
        services,
        schema_data,
        relations,
        coverage,
        provenance_inputs_res,
        provenance_models_res,
        only_fields_res,
    ) = if workers >= 2 {
        std::thread::scope(|scope| {
            let val_in = scope.spawn(|| provenance::validate_inputs(extension, &fields, &provenance));
            let val_mod = scope.spawn(|| provenance::validate_models(bytes, catalog, &provenance));
            let schemas_h = scope.spawn(|| schemas::read(schemas_list));
            let meta_h = scope.spawn(|| {
                let relations = metadata::relations(relations_list);
                let coverage = metadata::coverage(coverage_list);
                let only = metadata::only_fields(extension, &[1, 2, 3, 4, 5, 6, 7]);
                (relations, coverage, only)
            });
            let services = services::Services::open(catalog);
            let prov_in = val_in
                .join()
                .unwrap_or(Err(RuntimeCatalogError::Capability));
            let prov_mod = val_mod
                .join()
                .unwrap_or(Err(RuntimeCatalogError::Capability));
            let schema_data = schemas_h
                .join()
                .unwrap_or(Err(RuntimeCatalogError::Capability));
            let (relations, coverage, only_fields_res) = meta_h.join().unwrap_or((
                Err(RuntimeCatalogError::Capability),
                Err(RuntimeCatalogError::Capability),
                Err(RuntimeCatalogError::Capability),
            ));
            (
                services,
                schema_data,
                relations,
                coverage,
                prov_in,
                prov_mod,
                only_fields_res,
            )
        })
    } else {
        (
            services::Services::open(catalog),
            schemas::read(schemas_list),
            metadata::relations(relations_list),
            metadata::coverage(coverage_list),
            provenance::validate_inputs(extension, &fields, &provenance),
            provenance::validate_models(bytes, catalog, &provenance),
            metadata::only_fields(extension, &[1, 2, 3, 4, 5, 6, 7]),
        )
    };
    let services = services?;
    let (plans, decisions) = if workers >= 2 {
        std::thread::scope(|scope| {
            let dec_h = scope.spawn(|| metadata::decisions_parsed(decisions_list, &services));
            let plans = plans::read(version, &services, plans_list);
            let dec = dec_h
                .join()
                .unwrap_or(Err(RuntimeCatalogError::Capability));
            (plans, dec)
        })
    } else {
        (
            plans::read(version, &services, plans_list),
            metadata::decisions_parsed(decisions_list, &services),
        )
    };
    let plans = plans?;
    let schema_data = schema_data?;
    let relations = relations?;
    let coverage = coverage?;
    let decisions = decisions?;
    metadata::validate_decision_plans(&decisions, &plans)?;
    provenance_inputs_res?;
    provenance_models_res?;
    only_fields_res?;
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

fn validate_links(
    plans: &[CallablePlan<'_>],
    schemas: &[Arc<KindSchema>],
    names: &[super::KindNamePath],
    relations: &[super::RelationshipPlan],
    coverage: &[super::KindCoverage],
) -> Result<(), RuntimeCatalogError> {
    let mut schema_kinds = std::collections::HashSet::new();
    schema_kinds
        .try_reserve(schemas.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for schema in schemas {
        schema_kinds.insert(schema.kind().as_str());
    }
    let mut mapped_kinds = std::collections::HashSet::new();
    mapped_kinds
        .try_reserve(coverage.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for entry in coverage {
        if entry.mapped
            && let Some(kind) = entry.kind.as_ref()
        {
            mapped_kinds.insert(kind.as_str());
        }
    }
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
