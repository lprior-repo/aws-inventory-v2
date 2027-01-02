mod emission_sources;
pub mod encode;
mod model_path;
mod plan_validation;
mod plans;
mod provenance;
mod relations;
mod schemas;
pub(crate) mod selection;
pub(crate) mod skips;
pub use provenance::CatalogSources;

use inventory_core::catalog::MAX_CATALOG_BYTES;
use inventory_core::record::{FieldId, Key, Value};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RuntimeCatalogCompileError {
    #[error("compiled catalog is invalid")]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error(
        "runtime capability metadata is unsupported for service {service}, operation {operation}, path {path}"
    )]
    CapabilityContext {
        service: String,
        operation: String,
        path: String,
    },
    #[error(
        "missing catalog kind mapping for {service}/{operation}; run `moon run aws-inventory:catalog-bootstrap` to generate kind mappings before compiling; if it persists, review the operation's mapping"
    )]
    MissingOperationKind { service: String, operation: String },
    #[error("runtime capability metadata is unsupported for kind {kind}, path {path}: {reason}")]
    KindContext {
        kind: String,
        path: String,
        reason: &'static str,
    },
    #[error("model reference walk exceeds {limit} shape visits")]
    ReferenceWalkLimit { limit: usize },
    #[error("model reference declarations exceed {limit} entries")]
    ReferenceDeclarationsLimit { limit: usize },
    #[error("reference declaration on shape {shape} is invalid: {reason}")]
    ReferenceShape { shape: String, reason: &'static str },
    #[error("path {path} failed")]
    Path { path: String },
    #[error("runtime capability metadata is invalid or unsupported")]
    Capability,
    #[error("binary record encoding failed")]
    Record(#[from] inventory_core::record::RecordError),
    #[error("inventory metadata is invalid")]
    Inventory(#[from] inventory_core::inventory::InventoryError),
}

impl RuntimeCatalogCompileError {
    fn with_path_context(self, contextualize: impl FnOnce(Option<String>) -> Self) -> Self {
        if let Self::Path { path } = self {
            contextualize(Some(path))
        } else if matches!(self, Self::Capability) {
            contextualize(None)
        } else {
            self
        }
    }

    fn path(path: impl Into<String>) -> Self {
        Self::Path { path: path.into() }
    }
}

pub(crate) fn unknown_service(name: &str) -> RuntimeCatalogCompileError {
    RuntimeCatalogCompileError::CapabilityContext {
        service: name.to_owned(),
        operation: "-".to_owned(),
        path: "-".to_owned(),
    }
}

pub(crate) fn unknown_member(name: &str) -> RuntimeCatalogCompileError {
    RuntimeCatalogCompileError::CapabilityContext {
        service: "-".to_owned(),
        operation: "-".to_owned(),
        path: name.to_owned(),
    }
}
type Operations<'a> = BTreeMap<&'a str, inventory_core::catalog::Operation<'a>>;

pub(super) struct ServiceIndex<'a> {
    operations: BTreeMap<&'a str, Operations<'a>>,
    by_name: BTreeMap<&'a str, inventory_core::catalog::Service<'a>>,
    field_ids: BTreeMap<&'a str, FieldId>,
}

impl<'a> ServiceIndex<'a> {
    pub(crate) fn build(
        catalog: inventory_core::catalog::Catalog<'a>,
    ) -> Result<Self, RuntimeCatalogCompileError> {
        let mut operations = BTreeMap::new();
        let (by_name, field_ids) = catalog.services()?.try_fold(
            (BTreeMap::new(), BTreeMap::new()),
            |(mut services, mut fields), result| {
                let service = result?;
                let shape_id = service.shape_id()?;
                let namespace_key = shape_id
                    .split_once('#')
                    .and_then(|(namespace, _)| namespace.rsplit('.').next())
                    .ok_or(inventory_core::catalog::CatalogError::Reference)?;
                insert_service(&mut services, service.name()?, service)?;
                insert_service(&mut services, namespace_key, service)?;
                index_service_fields(&mut fields, &service)?;
                if let Some(entries) = index_operations(service) {
                    operations.insert(shape_id, entries);
                }
                Ok::<_, RuntimeCatalogCompileError>((services, fields))
            },
        )?;
        Ok(Self {
            by_name,
            field_ids,
            operations,
        })
    }

    pub(super) fn get(
        &self,
        key: &str,
    ) -> Result<inventory_core::catalog::Service<'a>, RuntimeCatalogCompileError> {
        self.by_name
            .get(key)
            .copied()
            .ok_or_else(|| unknown_service(key))
    }

    pub(super) fn field_id(&self, name: &str) -> Result<FieldId, RuntimeCatalogCompileError> {
        self.field_ids
            .get(name)
            .copied()
            .ok_or_else(|| unknown_member(name))
    }
}

fn index_operations(service: inventory_core::catalog::Service<'_>) -> Option<Operations<'_>> {
    let mut entries = BTreeMap::new();
    for operation in service.operations().ok()? {
        let resolved_operation = operation.ok()?;
        if entries
            .insert(resolved_operation.name().ok()?, resolved_operation)
            .is_some()
        {
            return None;
        }
    }
    Some(entries)
}

fn insert_service<'a>(
    index: &mut BTreeMap<&'a str, inventory_core::catalog::Service<'a>>,
    key: &'a str,
    service: inventory_core::catalog::Service<'a>,
) -> Result<(), RuntimeCatalogCompileError> {
    match index.get(key) {
        Some(existing) if existing.shape_id()? != service.shape_id()? => {
            Err(inventory_core::catalog::CatalogError::Reference.into())
        }
        Some(_) => Ok(()),
        None => {
            index.insert(key, service);
            Ok(())
        }
    }
}
fn index_service_fields<'a>(
    fields: &mut BTreeMap<&'a str, FieldId>,
    service: &inventory_core::catalog::Service<'a>,
) -> Result<(), inventory_core::catalog::CatalogError> {
    service.shapes()?.try_for_each(|shape| {
        shape?.members()?.try_for_each(|member| {
            let resolved_member = member?;
            let name = resolved_member.name()?;
            if fields
                .get(name)
                .is_some_and(|previous| *previous != resolved_member.id)
            {
                return Err(inventory_core::catalog::CatalogError::Reference);
            }
            fields.insert(name, resolved_member.id);
            Ok(())
        })
    })
}

pub fn augment(
    base_bytes: &[u8],
    checked: &crate::overlay::CheckedOverlays,
    kind_map: &crate::kind_map::KindMap,
    verified_endpoints: &BTreeMap<String, crate::endpoints::VerifiedEndpoint>,
) -> Result<Vec<u8>, RuntimeCatalogCompileError> {
    augment_with_sources(
        base_bytes,
        checked,
        kind_map,
        verified_endpoints,
        &CatalogSources::compiled(base_bytes),
    )
    .map(|(bytes, _)| bytes)
}

pub fn augment_with_sources(
    base_bytes: &[u8],
    checked: &crate::overlay::CheckedOverlays,
    kind_map: &crate::kind_map::KindMap,
    verified_endpoints: &BTreeMap<String, crate::endpoints::VerifiedEndpoint>,
    sources: &CatalogSources,
) -> Result<(Vec<u8>, encode::RelationsResult), RuntimeCatalogCompileError> {
    let mut root = decode_root(base_bytes)?;
    if root.contains_key(&Key::Field(FieldId::new(60_000)?)) {
        return Err(RuntimeCatalogCompileError::Capability);
    }
    let catalog = inventory_core::catalog::Catalog::borrow(base_bytes)?;
    sources.validate(catalog)?;
    let services = ServiceIndex::build(catalog)?;
    skips::validate(checked, kind_map).map_err(|error| {
        RuntimeCatalogCompileError::CapabilityContext {
            service: "-".to_owned(),
            operation: "skip".to_owned(),
            path: error.to_string(),
        }
    })?;
    model_path::validate_reviewed_paths(&model_path::ValidationContext {
        kinds: kind_map,
        checked,
        services: &services,
    })?;
    let plans = plans::compile(checked, kind_map, verified_endpoints, &services)?;
    let (extension, inactive) = compile_extension(checked, kind_map, &services, plans, sources)?;
    root.insert(Key::Field(FieldId::new(60_000)?), extension);
    let bytes = inventory_core::record::encode_container(&Value::Map(root), MAX_CATALOG_BYTES)?;
    let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)
        .map_err(|_| RuntimeCatalogCompileError::Capability)?;
    skips::validate_receipts(&runtime, checked)?;
    Ok((bytes, inactive))
}
fn decode_root(bytes: &[u8]) -> Result<BTreeMap<Key, Value>, RuntimeCatalogCompileError> {
    inventory_core::record::MapRef::from_container_bytes(bytes, MAX_CATALOG_BYTES)?
        .try_iter()?
        .map(|entry| {
            let (key, value) = entry?;
            Ok((key.to_key(), value.to_value()?))
        })
        .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()
        .map_err(RuntimeCatalogCompileError::Record)
}

fn compile_extension(
    checked: &crate::overlay::CheckedOverlays,
    kinds: &crate::kind_map::KindMap,
    services: &ServiceIndex<'_>,
    plans: Vec<Value>,
    sources: &CatalogSources,
) -> Result<(Value, encode::RelationsResult), RuntimeCatalogCompileError> {
    let mut relations = encode::relations(kinds, services, checked)?;
    let schemas = schemas::compile(kinds, services, Some(checked), &relations.rows)?;
    let rows = std::mem::take(&mut relations.rows);
    let extension = encode::extension(
        plans,
        schemas,
        rows,
        encode::coverage(kinds)?,
        plans::decisions(checked, services)?,
        sources,
        kinds,
    )?;
    Ok((extension, relations))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_service_names_service_field() {
        assert!(matches!(unknown_service("iam"),
            RuntimeCatalogCompileError::CapabilityContext { service, operation, path }
                if service == "iam" && operation == "-" && path == "-"));
    }

    #[test]
    fn unknown_member_names_path_field() {
        assert!(matches!(unknown_member("Missing"),
            RuntimeCatalogCompileError::CapabilityContext { service, operation, path }
                if service == "-" && operation == "-" && path == "Missing"));
    }
}
