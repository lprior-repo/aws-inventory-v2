use super::{RuntimeCatalogError, map, metadata};
use crate::inventory::{Column, Kind, KindSchema, ScalarType, SqlName};
use crate::record::{ListRef, ValueRef};
use std::sync::Arc;

pub(super) struct SchemaData {
    pub(super) schemas: Vec<Arc<KindSchema>>,
    pub(super) name_paths: Vec<super::super::KindNamePath>,
}

pub(super) fn read(list: ListRef<'_>) -> Result<SchemaData, RuntimeCatalogError> {
    let entries = metadata::bounded(list, schema, metadata::MAX_ITEMS)?;
    let mut kinds = Vec::new();
    kinds
        .try_reserve_exact(entries.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    kinds.extend(entries.iter().map(|(schema, _)| schema.kind()));
    kinds.sort_unstable();
    if kinds
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    drop(kinds);
    let mut schemas = Vec::new();
    schemas
        .try_reserve_exact(entries.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    let mut name_paths = Vec::new();
    name_paths
        .try_reserve_exact(entries.iter().filter(|(_, path)| path.is_some()).count())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for (schema, name_path) in entries {
        if let Some(path) = name_path {
            name_paths.push(super::super::KindNamePath {
                kind: schema.kind().clone(),
                path,
            });
        }
        schemas.push(Arc::new(schema));
    }
    Ok(SchemaData {
        schemas,
        name_paths,
    })
}

type SchemaEntry = (KindSchema, Option<Box<[crate::record::FieldId]>>);

fn schema(value: &ValueRef<'_>) -> Result<SchemaEntry, RuntimeCatalogError> {
    let fields = map(value)?;
    let kind = Kind::parse(&metadata::text(fields, 1)?)?;
    let table = SqlName::parse(&metadata::text(fields, 2)?)?;
    let columns = metadata::bounded(metadata::list(fields, 3)?, column, metadata::MAX_COLUMNS)?;
    let name_path = metadata::optional_id_path(fields, 4)?;
    if name_path
        .as_ref()
        .is_some_and(|path| !columns.iter().any(|column| column.path() == path.as_ref()))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    metadata::only_fields(fields, &[1, 2, 3, 4])?;
    Ok((KindSchema::new(kind, table, columns)?, name_path))
}

fn column(value: &ValueRef<'_>) -> Result<Column, RuntimeCatalogError> {
    let fields = map(value)?;
    let path = metadata::selected_path(metadata::list(fields, 1)?)?;
    let scalar = scalar(metadata::integer(fields, 2)?)?;
    metadata::only_fields(fields, &[1, 2])?;
    if path.is_empty() {
        return Ok(Column::selected_scalar(scalar));
    }
    Ok(Column::new(path.into_vec(), scalar)?)
}

const fn scalar(value: i64) -> Result<ScalarType, RuntimeCatalogError> {
    match value {
        0 => Ok(ScalarType::Bool),
        1 => Ok(ScalarType::Integer),
        2 => Ok(ScalarType::Real),
        3 => Ok(ScalarType::Text),
        4 => Ok(ScalarType::Blob),
        5 => Ok(ScalarType::Timestamp),
        6.. => Err(RuntimeCatalogError::Capability),
    }
}
