//! Disjoint observations under the batch's existing group locks.
//! Read-only eligibility checks precede every write and outbox enqueue. Any
//! dependency on another facet, grant or reference uses the ordered path.
use super::{
    Context, PgStore, StoreError, apply, batching, facet_write, keys::Keys, kind_rows, outbox,
    projection, queue, reconciliation, references, resource_write, resources, stats_for,
};
use crate::inventory::SweepId;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Transaction};
use std::collections::{BTreeMap, BTreeSet};

pub(super) async fn persist(
    store: &PgStore,
    tx: &mut Transaction<'_, Postgres>,
    inputs: &[batching::Input<'_>],
    pending: &mut outbox::Pending,
) -> Result<Option<Vec<batching::Outcome>>, StoreError> {
    let mut contexts = Vec::with_capacity(inputs.len());
    for input in inputs {
        let page = input
            .item
            .page()
            .ok_or(StoreError::Invalid("expected page"))?;
        contexts.push(Context::new(&store.registry, page, &input.direct)?);
    }
    let observations = contexts.iter().flat_map(|context| {
        context
            .page
            .observations
            .iter()
            .map(move |obs| (obs.key(), context.page.observed_at_ms))
    });
    let parents = contexts
        .iter()
        .filter_map(|context| context.page.lease.scope().parent());
    let Some(mut states) = independent_states(observations, parents) else {
        return Ok(None);
    };
    let keys: Vec<_> = states.keys().copied().collect();
    if !keys.is_empty()
        && (reconciliation::has_related_rows(tx, &keys).await?
            || !resources::load_single(tx, &mut states).await?)
    {
        return Ok(None);
    }

    let mut outcomes = Vec::with_capacity(contexts.len());
    let mut owners = Vec::with_capacity(keys.len());
    for context in &contexts {
        if !apply(context, &mut states)?.is_empty() {
            return Ok(None);
        }
        let page = context.page;
        for observation in &page.observations {
            let key = observation.key();
            let state = states
                .get_mut(key)
                .ok_or(StoreError::Invalid("missing grouped resource"))?;
            // A different previous source would require merging retained facets.
            if state.facets.len() != 1 {
                return Ok(None);
            }
            if state.facet_changed {
                resources::prepare(state, page.observed_at_ms)?;
                if state
                    .prepared
                    .as_ref()
                    .is_some_and(|row| !row.aggregate.references.is_empty())
                {
                    return Ok(None);
                }
            }
            owners.push((key, context));
        }
        let stats = stats_for(
            page.observations
                .iter()
                .filter_map(|obs| states.get(obs.key())),
        )?;
        outcomes.push(batching::Outcome {
            stats,
            repeated_token: false,
            keep_until: None,
        });
    }

    resource_write::grouped(tx, &states).await?;
    if !owners.is_empty() {
        observe(tx, &owners).await?;
    }
    kind_rows::persist(
        tx,
        &store.registry,
        &states,
        Some(store.config.copy_min_rows()),
    )
    .await?;
    facet_write::single_source(tx, &states).await?;
    // Reviewed evidence is independent of unresolved-reference membership.
    references::persist(tx, &store.registry, &states).await?;
    pending.enqueue(&projection(&states, BTreeSet::new()));
    if inputs.iter().all(|input| input.item.done()) {
        queue::advance_pages(tx, inputs).await?;
    } else {
        queue::continuation::advance(tx, inputs, &mut outcomes).await?;
    }
    Ok(Some(outcomes))
}

// Unchanged resources must also refresh their ownership and sweep. Keep all
// arrays in observation order, independently of sorting by resource key.
const OBSERVE: &str = "
WITH input AS (
    SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[],
        $5::bytea[], $6::bigint[], $7::text[], $8::text[], $9::text[], $10::text[], $11::text[], $12::bytea[], $13::bytea[], $14::bytea[])
    u(account,region,kind,id,scope_key,seen,sweep,pa,pr,pk,pid,work_scope,root_scope,authority)
), observed AS (
    INSERT INTO resource_scopes(account,region,kind,id,scope_key,work_scope_key,planned_root_scope_key,authority_fingerprint,last_seen,missing_complete,observed_sweep)
    SELECT account,region,kind,id,scope_key,work_scope,root_scope,authority,seen,0,sweep FROM input
    ON CONFLICT(account,region,kind,id,scope_key) DO UPDATE SET
      last_seen=EXCLUDED.last_seen,missing_complete=0,observed_sweep=EXCLUDED.observed_sweep,
      work_scope_key=EXCLUDED.work_scope_key,planned_root_scope_key=COALESCE(EXCLUDED.planned_root_scope_key,resource_scopes.planned_root_scope_key),authority_fingerprint=COALESCE(EXCLUDED.authority_fingerprint,resource_scopes.authority_fingerprint)
)
INSERT INTO resource_parents(parent_account,parent_region,parent_kind,parent_id,
                              child_account,child_region,child_kind,child_id,scope_key)
SELECT pa,pr,pk,pid,account,region,kind,id,scope_key FROM input WHERE pid IS NOT NULL
ON CONFLICT DO NOTHING";

async fn observe(
    tx: &mut Transaction<'_, Postgres>,
    owners: &[(&ResourceKey, &Context<'_>)],
) -> Result<(), StoreError> {
    let keys = Keys::new(owners.iter().map(|(key, _)| *key));
    let contexts = owners.iter().map(|(_, context)| *context);
    let parents = contexts.clone().map(|c| c.page.lease.scope().parent());
    let work_scopes = contexts
        .clone()
        .map(|context| {
            crate::inventory::work::transitions::encode_scope(context.page.lease.scope())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut lineages: Vec<Option<([u8; 32], Vec<u8>)>> = Vec::with_capacity(owners.len());
    lineages.resize_with(owners.len(), || None);
    let mut sweeps: Vec<(&SweepId, Vec<usize>, Vec<_>)> = Vec::new();
    for (index, ((_, context), scope)) in owners.iter().zip(&work_scopes).enumerate() {
        let sweep = context.page.lease.sweep();
        if let Some((_, indices, scopes)) = sweeps.iter_mut().find(|(seen, _, _)| *seen == sweep) {
            indices.push(index);
            scopes.push(scope.clone());
        } else {
            sweeps.push((sweep, vec![index], vec![scope.clone()]));
        }
    }
    for (sweep, indices, scopes) in sweeps {
        let loaded =
            crate::inventory::postgres::work::load_work_scope_lineages(tx, sweep, &scopes).await?;
        for (index, lineage) in indices.into_iter().zip(loaded) {
            if let Some(slot) = lineages.get_mut(index) {
                *slot = lineage;
            }
        }
    }
    sqlx::query(OBSERVE)
        .bind(keys.accounts)
        .bind(keys.regions)
        .bind(keys.kinds)
        .bind(keys.ids)
        .bind(
            contexts
                .clone()
                .map(|c| c.identity.source.as_ref())
                .collect::<Vec<_>>(),
        )
        .bind(
            contexts
                .clone()
                .map(|c| c.page.observed_at_ms)
                .collect::<Vec<_>>(),
        )
        .bind(
            contexts
                .map(|c| c.page.lease.sweep().as_str())
                .collect::<Vec<_>>(),
        )
        .bind(
            parents
                .clone()
                .map(|p| p.map(|k| k.account.as_str()))
                .collect::<Vec<_>>(),
        )
        .bind(
            parents
                .clone()
                .map(|p| p.map(|k| k.region.as_str()))
                .collect::<Vec<_>>(),
        )
        .bind(
            parents
                .clone()
                .map(|p| p.map(|k| k.kind.as_str()))
                .collect::<Vec<_>>(),
        )
        .bind(
            parents
                .map(|p| p.map(|k| k.id.as_str()))
                .collect::<Vec<_>>(),
        )
        .bind(work_scopes)
        .bind(
            lineages
                .iter()
                .map(|lineage| lineage.as_ref().map(|(_, root)| root.as_slice()))
                .collect::<Vec<_>>(),
        )
        .bind(
            lineages
                .iter()
                .map(|lineage| {
                    lineage
                        .as_ref()
                        .map(|(fingerprint, _)| fingerprint.to_vec())
                })
                .collect::<Vec<_>>(),
        )
        .execute(&mut **tx)
        .await?;
    Ok(())
}

// Grouping must neither merge two observations for the same key nor make
// a parent written by a later page available early.
fn independent_states<'a>(
    observations: impl Iterator<Item = (&'a ResourceKey, i64)>,
    mut parents: impl Iterator<Item = &'a ResourceKey>,
) -> Option<BTreeMap<&'a ResourceKey, resources::State<'a>>> {
    let mut states = BTreeMap::new();
    for (key, at) in observations {
        if states.insert(key, resources::initial(key, at)).is_some() {
            return None;
        }
    }
    if parents.any(|key| states.contains_key(key)) {
        return None;
    }
    Some(states)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use proptest::prelude::*;

    fn key(n: u8) -> Result<ResourceKey, StoreError> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse(if n.is_multiple_of(2) {
                "us-east-1"
            } else {
                "us-west-2"
            })?,
            kind: Kind::parse("AWS::Example::Kind0")?,
            id: ResourceId::parse(&n.wrapping_shr(1).to_string())?,
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]
        #[test]
        fn grouping_requires_unique_children_and_no_parent_dependencies(
            ids in proptest::collection::vec((0u8..64, any::<i64>()), 0..20),
            parents in proptest::collection::vec(0u8..64, 0..6),
        ) {
            let expected = ids.iter().enumerate().all(|(i, (id, _))| {
                !parents.contains(id) && !ids.iter().take(i).any(|(other, _)| other == id)
            });
            let children = ids.iter().map(|(id, _)| key(*id)).collect::<Result<Vec<_>,_>>()?;
            let parents = parents.into_iter().map(key).collect::<Result<Vec<_>,_>>()?;
            let states = independent_states(children.iter().zip(ids.iter().map(|(_, at)| *at)), parents.iter());
            prop_assert_eq!(states.is_some(), expected);
            if let Some(states) = states {
                prop_assert_eq!(states.len(), children.len());
                for (child, (_, at)) in children.iter().zip(ids) {
                    prop_assert_eq!(states.get(child).map(|state| state.first_seen), Some(at));
                }
            }
        }
    }
}
