use super::{arrays::Array, keys::Keys, resources::State};
use crate::inventory::{SchemaRegistry, StoreError, commit::reference_path};
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, QueryBuilder, Row, Transaction};
use std::collections::BTreeMap;

pub(super) async fn unchanged(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
    states: &BTreeMap<&ResourceKey, State<'_>>,
) -> Result<Vec<Vec<u8>>, StoreError> {
    let changed = states.values().filter(|state| state.facet_changed);
    let Some(first) = changed.clone().next() else {
        return Ok(Vec::new());
    };
    if changed
        .clone()
        .any(|s| s.old_hash.is_none() || s.key.kind != first.key.kind)
    {
        return Ok(Vec::new());
    }
    let schema = registry
        .schema(first.key.kind.as_str())
        .ok_or(StoreError::Invalid("observation kind has no schema"))?;
    let columns = registry.lookup_columns(schema);
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let rows = changed
        .map(|state| {
            state
                .prepared
                .as_ref()
                .ok_or(StoreError::Invalid("resource was not prepared"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let keys = Keys::new(rows.iter().map(|row| row.aggregate.observation.key()));
    let mut query = QueryBuilder::new("SELECT count(*)");
    for (index, column) in columns.iter().enumerate() {
        query
            .push(",bool_and(p.\"")
            .push(column.name())
            .push("\" IS NOT DISTINCT FROM i.v")
            .push(index)
            .push(")");
    }
    query
        .push(" FROM \"")
        .push(schema.table().as_str())
        .push("\" p JOIN UNNEST(");
    keys.bind_arrays(&mut query);
    for column in &columns {
        query.push(",");
        Array::new(&rows, column)?.bind(&mut query);
    }
    query.push(") i(account,region,kind,id");
    for index in 0..columns.len() {
        query.push(",v").push(index);
    }
    query.push(") USING(account,region,id)");
    let result = query.build().fetch_one(&mut **tx).await?;
    if usize::try_from(result.try_get::<i64, _>(0)?).ok() != Some(rows.len()) {
        return Ok(Vec::new());
    }
    let mut unchanged = Vec::new();
    for (index, column) in columns.iter().enumerate() {
        if result.try_get::<bool, _>(index.saturating_add(1))? {
            unchanged.push(reference_path(column.path()));
        }
    }
    Ok(unchanged)
}
