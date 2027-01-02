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

pub(super) struct Decoded<'a> {
    pub(super) services: Arc<[(&'a str, crate::catalog::Service<'a>)]>,
    pub(super) plans: Vec<CallablePlan<'a>>,
    pub(super) schemas: Vec<Arc<KindSchema>>,
    pub(super) name_paths: Vec<super::KindNamePath>,
    pub(super) relations: Vec<super::RelationshipPlan>,
    pub(super) coverage: Vec<super::KindCoverage>,
    pub(super) decisions: Vec<super::ReviewDecision>,
    pub(super) provenance: super::CatalogSourceProvenance,
}

pub(super) fn read<'a>(
    bytes: &'a [u8],
    catalog: &Catalog<'a>,
) -> Result<Decoded<'a>, RuntimeCatalogError> {
    let extension = Extension::read(catalog.root)?;
    let parallel = std::thread::available_parallelism().is_ok_and(|count| count.get() > 1);
    decode(bytes, catalog, extension, parallel)
}

struct Extension<'a> {
    map: MapRef<'a>,
    fields: FieldPositions,
    version: i64,
    provenance: super::CatalogSourceProvenance,
    plans: ListRef<'a>,
    schemas: ListRef<'a>,
    relations: ListRef<'a>,
    coverage: ListRef<'a>,
    decisions: ListRef<'a>,
}

impl<'a> Extension<'a> {
    fn read(root: MapRef<'a>) -> Result<Self, RuntimeCatalogError> {
        let extension = match root.get_field(FieldId::new(60_000)?)? {
            Some(ValueRef::Map(value)) => value,
            Some(_) => return Err(RuntimeCatalogError::Capability),
            None => return Err(RuntimeCatalogError::MissingExtension),
        };
        let fields = FieldPositions::read(extension)?;
        let version = integer_value(&fields.value(extension, 1)?)?;
        validate_version(version)?;
        let section = |id| list_value(&fields.value(extension, id)?);
        Ok(Self {
            map: extension,
            version,
            provenance: provenance::read(map(&fields.value(extension, 7)?)?)?,
            plans: section(2)?,
            schemas: section(3)?,
            relations: section(4)?,
            coverage: section(5)?,
            decisions: section(6)?,
            fields,
        })
    }
}

fn decode<'a>(
    bytes: &'a [u8],
    catalog: &Catalog<'a>,
    extension: Extension<'a>,
    parallel: bool,
) -> Result<Decoded<'a>, RuntimeCatalogError> {
    let (services, schema_data, metadata, inputs, models) = std::thread::scope(|scope| {
        let inputs = schedule(scope, parallel, || {
            provenance::validate_inputs(extension.map, &extension.fields, &extension.provenance)
        });
        let models = schedule(scope, parallel, || {
            provenance::validate_models(bytes, catalog, &extension.provenance)
        });
        let schemas = schedule(scope, parallel, || schemas::read(extension.schemas));
        let metadata = schedule(scope, parallel, || {
            let relations = metadata::relations(extension.relations)?;
            let coverage = metadata::coverage(extension.coverage)?;
            let fields = metadata::only_fields(extension.map, &[1, 2, 3, 4, 5, 6, 7]);
            Ok((relations, coverage, fields))
        });
        let services = services::Services::open(catalog);
        (services, schemas(), metadata(), inputs(), models())
    });
    let resolved_services = services?;
    let (plans, decisions) = std::thread::scope(|scope| {
        let decisions = schedule(scope, parallel, || {
            metadata::decisions_parsed(extension.decisions, &resolved_services)
        });
        let plans = plans::read(extension.version, &resolved_services, extension.plans);
        (plans, decisions())
    });
    let resolved_plans = plans?;
    let schemas::SchemaData {
        schemas,
        name_paths,
    } = schema_data?;
    let (relations, coverage, fields) = metadata?;
    let resolved_decisions = decisions?;
    metadata::validate_decision_plans(&resolved_decisions, &resolved_plans)?;
    inputs?;
    models?;
    fields?;
    plans::validate_model_links(
        &resolved_plans,
        &schemas,
        &name_paths,
        &relations,
        &coverage,
    )?;
    Ok(Decoded {
        services: resolved_services.into_views(),
        plans: resolved_plans,
        schemas,
        provenance: extension.provenance,
        name_paths,
        relations,
        coverage,
        decisions: resolved_decisions,
    })
}

fn schedule<'scope, T: Send + 'scope>(
    scope: &'scope std::thread::Scope<'scope, '_>,
    parallel: bool,
    task: impl FnOnce() -> Result<T, RuntimeCatalogError> + Copy + Send + 'scope,
) -> impl FnOnce() -> Result<T, RuntimeCatalogError> + 'scope {
    let handle =
        if parallel && let Ok(worker) = std::thread::Builder::new().spawn_scoped(scope, task) {
            Some(worker)
        } else {
            None
        };
    move || {
        handle.map_or_else(task, |worker| {
            worker.join().map_err(|_| RuntimeCatalogError::Capability)?
        })
    }
}

const fn validate_version(version: i64) -> Result<(), RuntimeCatalogError> {
    if version == super::RUNTIME_METADATA_VERSION || version == super::RUNTIME_METADATA_VERSION - 1
    {
        Ok(())
    } else {
        Err(RuntimeCatalogError::ExtensionVersion(version))
    }
}

#[test]
fn extension_workers_preserve_pinned_catalog_order() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = super::test_support::base()?;
    let catalog = Catalog::borrow(bytes)?;
    let run = |parallel| decode(bytes, &catalog, Extension::read(catalog.root)?, parallel);
    let inline = run(false)?;
    let concurrent = run(true)?;
    assert!(!inline.plans.is_empty());
    assert!(inline.plans.iter().any(|plan| {
        plan.service_name() == "ec2" && plan.operation_name() == "DescribeInstances"
    }));
    assert_eq!(inline.plans.len(), concurrent.plans.len());
    for (left, right) in inline.plans.iter().zip(concurrent.plans.iter()) {
        assert_eq!(left.service_name(), right.service_name());
        assert_eq!(left.operation_name(), right.operation_name());
        assert_eq!(left.kind(), right.kind());
    }
    assert_eq!(inline.schemas, concurrent.schemas);
    assert_eq!(inline.name_paths, concurrent.name_paths);
    assert_eq!(inline.relations, concurrent.relations);
    assert_eq!(inline.coverage, concurrent.coverage);
    assert_eq!(inline.decisions, concurrent.decisions);
    Ok(())
}

pub(super) fn map<'a>(value: &ValueRef<'a>) -> Result<MapRef<'a>, RuntimeCatalogError> {
    (*value).as_map().ok_or(RuntimeCatalogError::Capability)
}

pub(super) fn list_value<'a>(value: &ValueRef<'a>) -> Result<ListRef<'a>, RuntimeCatalogError> {
    (*value).as_list().ok_or(RuntimeCatalogError::Capability)
}

pub(super) fn integer_value(value: &ValueRef<'_>) -> Result<i64, RuntimeCatalogError> {
    value.as_int().ok_or(RuntimeCatalogError::Capability)
}

pub(super) fn text_value(value: &ValueRef<'_>) -> Result<String, RuntimeCatalogError> {
    match *value {
        ValueRef::Text(text_value_2)
            if !text_value_2.is_empty() && text_value_2.len() <= 16_384 =>
        {
            Ok(text_value_2.to_owned())
        }
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_)
        | ValueRef::Map(_) => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn lookup(map: MapRef<'_>, key: u32) -> Result<ValueRef<'_>, RuntimeCatalogError> {
    let field = FieldId::new(key)?;
    map.get_field(field)?.ok_or(RuntimeCatalogError::Capability)
}
