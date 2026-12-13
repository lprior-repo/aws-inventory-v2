use super::super::facets::Context;
use super::{State, append, append_facet, ordinal};
use crate::inventory::StoreError;
use crate::inventory::postgres::commit::keys::Keys;
use futures_util::TryStreamExt;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;

const LOAD: &str = "SELECT u.ordinal,r.content_hash,r.first_seen,r.last_changed,r.name AS resource_name,f.* FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[]) WITH ORDINALITY u(account,region,kind,id,ordinal) JOIN resources r USING(account,region,kind,id) LEFT JOIN resource_facets f USING(account,region,kind,id) ORDER BY u.ordinal";

pub(in crate::inventory::postgres) async fn load(
    tx: &mut Transaction<'_, Postgres>,
    states: &mut BTreeMap<&ResourceKey, State<'_>>,
) -> Result<(), StoreError> {
    load_facets(tx, states, false).await.map(|_| ())
}

pub(in crate::inventory::postgres::commit) async fn load_single(
    tx: &mut Transaction<'_, Postgres>,
    states: &mut BTreeMap<&ResourceKey, State<'_>>,
) -> Result<bool, StoreError> {
    load_facets(tx, states, true).await
}

async fn load_facets(
    tx: &mut Transaction<'_, Postgres>,
    states: &mut BTreeMap<&ResourceKey, State<'_>>,
    single: bool,
) -> Result<bool, StoreError> {
    let ordered: Vec<_> = states.keys().copied().collect();
    let keys = Keys::new(ordered.iter().copied());
    let mut rows = sqlx::query(LOAD)
        .bind(keys.accounts)
        .bind(keys.regions)
        .bind(keys.kinds)
        .bind(keys.ids)
        .fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        let key = ordered
            .get(ordinal(&row)?)
            .ok_or(StoreError::Invalid("resource index exceeds bounds"))?;
        let state = states
            .get_mut(key)
            .ok_or(StoreError::Invalid("resource key is absent"))?;
        if single && !state.facets.is_empty() {
            return Ok(false);
        }
        append(state, &row, None)?;
    }
    Ok(true)
}

// Only changed existing resources need the other sources' payloads. The caller
// has already replaced the incoming facet, so exclude that exact source here.
// Resource-group locks remain held across both reads and aggregate rebuilding.
// Ordinals route interleaved rows; aggregation supplies canonical facet order.
const LOAD_OTHER: &str = "SELECT u.ordinal,f.* FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[]) WITH ORDINALITY u(account,region,kind,id,ordinal) JOIN resource_facets f USING(account,region,kind,id) WHERE NOT(f.service=$5 AND f.operation=$6 AND f.source_key=$7)";

pub(in crate::inventory::postgres::commit) async fn load_changed<'a>(
    tx: &mut Transaction<'_, Postgres>,
    states: &mut BTreeMap<&'a ResourceKey, State<'a>>,
    context: &Context<'_>,
) -> Result<(), StoreError> {
    let ordered: Vec<_> = states
        .values()
        .filter(|state| state.old_hash.is_some() && state.facet_changed)
        .map(|state| state.key)
        .collect();
    if ordered.is_empty() {
        return Ok(());
    }
    let keys = Keys::new(ordered.iter().copied());
    let rows = sqlx::query(LOAD_OTHER)
        .bind(keys.accounts)
        .bind(keys.regions)
        .bind(keys.kinds)
        .bind(keys.ids)
        .bind(context.identity.service.as_ref())
        .bind(context.identity.operation.as_ref())
        .bind(context.identity.source.as_ref())
        .fetch(&mut **tx);
    rows.map_err(StoreError::from)
        .try_for_each(|row| std::future::ready(append_changed(states, &ordered, &row, context)))
        .await
}

fn append_changed<'a>(
    states: &mut BTreeMap<&'a ResourceKey, State<'a>>,
    ordered: &[&'a ResourceKey],
    row: &sqlx::postgres::PgRow,
    context: &Context<'_>,
) -> Result<(), StoreError> {
    let key = ordered
        .get(ordinal(row)?)
        .ok_or(StoreError::Invalid("resource index exceeds bounds"))?;
    let state = states
        .get_mut(key)
        .ok_or(StoreError::Invalid("resource key is absent"))?;
    append_facet(state, row, Some(context))
}
