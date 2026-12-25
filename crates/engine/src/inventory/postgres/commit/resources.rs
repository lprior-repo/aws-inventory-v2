mod retained;

pub(in crate::inventory::postgres) use retained::load as retained;
pub(super) use retained::{load_changed, load_single};

use super::facets::{self, Context, Facet};
use super::keys::Keys;
use crate::inventory::facets::Aggregate;
use crate::inventory::{PageCommit, StoreError};
use futures_util::TryStreamExt;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeMap;

// Ordinals address states directly; sorting wide facet payloads adds no contract.
// Materialize one resource match for observation, parent links, and facets.
const LOAD: &str = "WITH input AS (SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[]) WITH ORDINALITY u(account,region,kind,id,ordinal)), existing AS MATERIALIZED (SELECT input.*,r.content_hash,r.first_seen,r.last_changed,r.name AS resource_name FROM input JOIN resources r USING(account,region,kind,id)), seen AS (INSERT INTO resource_scopes(account,region,kind,id,scope_key,work_scope_key,planned_root_scope_key,authority_fingerprint,last_seen,missing_complete,observed_sweep) SELECT account,region,kind,id,$5,$14,$15,$16,$6,0,$7 FROM existing ON CONFLICT(account,region,kind,id,scope_key) DO UPDATE SET last_seen=EXCLUDED.last_seen,missing_complete=0,observed_sweep=EXCLUDED.observed_sweep,work_scope_key=EXCLUDED.work_scope_key,planned_root_scope_key=COALESCE(EXCLUDED.planned_root_scope_key,resource_scopes.planned_root_scope_key),authority_fingerprint=COALESCE(EXCLUDED.authority_fingerprint,resource_scopes.authority_fingerprint)), parents AS (INSERT INTO resource_parents(parent_account,parent_region,parent_kind,parent_id,child_account,child_region,child_kind,child_id,scope_key) SELECT $8,$9,$10,$11,account,region,kind,id,$5 FROM existing WHERE $8::text IS NOT NULL ON CONFLICT DO NOTHING) SELECT existing.ordinal,existing.content_hash,existing.first_seen,existing.last_changed,existing.resource_name,f.* FROM existing LEFT JOIN resource_facets f ON f.account=existing.account AND f.region=existing.region AND f.kind=existing.kind AND f.id=existing.id AND f.source_key=$5 AND f.service=$12 AND f.operation=$13";

pub(in crate::inventory::postgres) struct State<'a> {
    pub key: &'a ResourceKey,
    pub old_hash: Option<[u8; 32]>,
    pub old_name: Option<String>,
    pub first_seen: i64,
    pub last_changed: i64,
    pub facets: Vec<Facet<'a>>,
    pub facet_changed: bool,
    pub prepared: Option<Prepared>,
}

pub(in crate::inventory::postgres) struct Prepared {
    pub aggregate: Aggregate,
    pub hash: [u8; 32],
    pub content_changed: bool,
    pub first_seen: i64,
    pub last_changed: i64,
    pub new: bool,
}

pub(super) fn states(page: &PageCommit) -> BTreeMap<&ResourceKey, State<'_>> {
    page.observations
        .iter()
        .map(|observation| {
            let key = observation.key();
            (key, initial(key, page.observed_at_ms))
        })
        .collect()
}

pub(in crate::inventory::postgres) fn initial(key: &ResourceKey, at: i64) -> State<'_> {
    State {
        key,
        old_hash: None,
        old_name: None,
        first_seen: at,
        last_changed: at,
        facets: Vec::new(),
        facet_changed: false,
        prepared: None,
    }
}

pub(super) async fn load(
    tx: &mut Transaction<'_, Postgres>,
    states: &mut BTreeMap<&ResourceKey, State<'_>>,
    context: &Context<'_>,
) -> Result<(), StoreError> {
    if states.is_empty() {
        return Ok(());
    }
    // BTreeMap key and value iteration share the same order. Keep that order
    // for SQL ordinals, then address mutable states directly by ordinal.
    let mut ordered = states.values_mut().collect::<Vec<_>>();
    let keys = Keys::new(ordered.iter().map(|state| state.key));
    let work_scope = crate::inventory::work::transitions::encode_scope(context.page.lease.scope())?;
    let lineage = crate::inventory::postgres::work::load_work_scope_lineage(
        tx,
        context.page.lease.sweep(),
        &work_scope,
    )
    .await?;
    let mut rows = select(
        &keys,
        context.page,
        &context.identity.source,
        &work_scope,
        lineage.as_ref().map(|(_, root)| root.as_slice()),
        lineage
            .as_ref()
            .map(|(fingerprint, _)| fingerprint.as_slice()),
    )
    .fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        let index = ordinal(&row)?;
        let state = ordered
            .get_mut(index)
            .map(|state| &mut **state)
            .ok_or(StoreError::Invalid("resource index exceeds bounds"))?;
        append(state, &row, Some(context))?;
    }
    Ok(())
}

pub(super) fn ordinal(row: &PgRow) -> Result<usize, StoreError> {
    usize::try_from(row.try_get::<i64, _>("ordinal")?)
        .ok()
        .and_then(|value| value.checked_sub(1))
        .ok_or(StoreError::Invalid("resource index exceeds bounds"))
}

fn append(
    state: &mut State<'_>,
    row: &PgRow,
    context: Option<&Context<'_>>,
) -> Result<(), StoreError> {
    if state.old_hash.is_none() {
        state.old_hash = Some(
            row.try_get::<&[u8], _>("content_hash")?
                .try_into()
                .map_err(|_| StoreError::Invalid("resource hash is not 32 bytes"))?,
        );
        state.old_name = row.try_get("resource_name")?;
        state.first_seen = row.try_get("first_seen")?;
        state.last_changed = row.try_get("last_changed")?;
    }
    append_facet(state, row, context)
}

fn append_facet(
    state: &mut State<'_>,
    row: &PgRow,
    context: Option<&Context<'_>>,
) -> Result<(), StoreError> {
    if row.try_get::<Option<&[u8]>, _>("source_key")?.is_some() {
        if state.facets.len() >= 4096 {
            return Err(StoreError::Invalid("resource facet count exceeds bounds"));
        }
        state.facets.push(facets::decode(row, context)?);
    }
    Ok(())
}

pub(in crate::inventory::postgres) fn prepare(
    state: &mut State<'_>,
    at: i64,
) -> Result<(), StoreError> {
    let aggregate = facets::build(state.key, &mut state.facets)?;
    let hash = *aggregate.observation.content_hash().as_bytes();
    let content_changed =
        state.old_hash != Some(hash) || state.old_name.as_deref() != aggregate.observation.name();
    state.prepared = Some(Prepared {
        aggregate,
        hash,
        content_changed,
        first_seen: state.first_seen,
        last_changed: if content_changed {
            at
        } else {
            state.last_changed
        },
        new: state.old_hash.is_none(),
    });
    Ok(())
}

fn select(
    keys: &Keys<'_>,
    page: &PageCommit,
    scope: &[u8],
    work_scope: &[u8],
    planned_root: Option<&[u8]>,
    authority: Option<&[u8]>,
) -> sqlx::query::Query<'static, Postgres, sqlx::postgres::PgArguments> {
    let parent = page.lease.scope().parent();
    sqlx::query(LOAD)
        .bind(&keys.accounts)
        .bind(&keys.regions)
        .bind(&keys.kinds)
        .bind(&keys.ids)
        .bind(scope)
        .bind(page.observed_at_ms)
        .bind(page.lease.sweep().as_str())
        .bind(parent.map(|key| key.account.as_str()))
        .bind(parent.map(|key| key.region.as_str()))
        .bind(parent.map(|key| key.kind.as_str()))
        .bind(parent.map(|key| key.id.as_str()))
        .bind(page.lease.scope().service().as_str())
        .bind(page.lease.scope().operation().as_str())
        .bind(work_scope)
        .bind(planned_root)
        .bind(authority)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

    #[test]
    fn mutable_ordinal_states_follow_the_key_array_order() -> Result<(), Box<dyn std::error::Error>>
    {
        let account = AccountId::parse("123456789012")?;
        let kind = Kind::parse("aws::svc::Resource")?;
        let owned = ["c", "a", "b"].map(|id| ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: kind.clone(),
            id: ResourceId::parse(id).expect("fixture resource id is valid"),
        });
        let mut states = BTreeMap::new();
        for key in &owned {
            states.insert(key, initial(key, 0));
        }
        let expected = states.keys().copied().collect::<Vec<_>>();
        let actual = states
            .values_mut()
            .map(|state| state.key)
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        Ok(())
    }
}
