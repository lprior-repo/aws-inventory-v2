mod storage;

use super::keys::Keys;
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{
    PageCommit, ScopeFinish, StoreError, SweepId, TagCoverage, TagObservation, TagSource, WorkLease,
};
use futures_util::TryStreamExt;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeSet;

const STATUS: &str = "
WITH input AS (
    SELECT u.*
    FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[],
                $7::bigint[],$8::text[],$9::bytea[],$10::bytea[])
        WITH ORDINALITY u(a,r,k,id,c,s,selected_at,selected_sweep,producer,observation_scope,ordinal)
), accepted AS (
    INSERT INTO inventory.tag_observations AS old
        (account,region,kind,id,coverage,observed_at,last_complete_at,dedicated_sweep,
         dedicated_coverage,dedicated_scope,inline_sweep,selected_source,selected_observed_at,
         selected_sweep,observation_scope,observation_sweep,dedicated_observed_at,dedicated_last_complete_at)
    SELECT i.a,i.r,i.k,i.id,i.c,$11::bigint,NULL,
           CASE WHEN i.s='dedicated' THEN i.selected_sweep ELSE '' END,
           CASE WHEN i.s='dedicated' THEN i.c ELSE '' END,
           CASE WHEN i.s='dedicated' THEN COALESCE(i.producer,trusted.dedicated_scope) END,
           CASE WHEN i.s='inline' THEN i.selected_sweep ELSE '' END,
           i.s,i.selected_at,i.selected_sweep,i.observation_scope,$12::text,
           CASE WHEN i.s='dedicated' THEN i.selected_at END,
           CASE WHEN i.s='dedicated' AND i.c='complete' THEN i.selected_at END
    FROM input i JOIN inventory.resources x ON (x.account,x.region,x.kind,x.id)=(i.a,i.r,i.k,i.id)
    LEFT JOIN inventory.tag_observations trusted
      ON (trusted.account,trusted.region,trusted.kind,trusted.id)=(i.a,i.r,i.k,i.id)
     AND trusted.dedicated_sweep=i.selected_sweep
     AND trusted.selected_sweep=i.selected_sweep
     AND trusted.dedicated_scope IS NOT NULL
     AND trusted.dedicated_coverage='complete'
     AND trusted.selected_source='dedicated'
     AND trusted.payload_source='dedicated'
     AND trusted.payload_sweep=i.selected_sweep
     AND trusted.observation_scope=trusted.dedicated_scope
     AND trusted.dedicated_scope=i.observation_scope
    WHERE (i.selected_sweep=$12::text OR (i.s='dedicated' AND trusted.id IS NOT NULL))
      AND i.selected_sweep<>''
      AND (i.s<>'inline' OR i.selected_sweep=$12::text)
      AND i.observation_scope IS NOT NULL
      AND (i.s<>'dedicated' OR (i.selected_sweep=$12::text AND i.producer IS NOT NULL
                                AND i.producer=i.observation_scope)
           OR (i.selected_sweep<>$12::text AND trusted.id IS NOT NULL
               AND trusted.dedicated_scope=i.observation_scope))
    ON CONFLICT(account,region,kind,id) DO UPDATE SET
        coverage=CASE WHEN EXCLUDED.selected_source='inline'
                           AND old.selected_source='dedicated'
                           AND old.coverage<>'complete'
                           AND old.dedicated_sweep=EXCLUDED.selected_sweep
                           AND old.dedicated_scope=EXCLUDED.observation_scope
                      THEN old.coverage ELSE EXCLUDED.coverage END,
        observed_at=GREATEST(old.observed_at,EXCLUDED.observed_at),
        dedicated_sweep=CASE WHEN EXCLUDED.dedicated_scope IS NOT NULL THEN EXCLUDED.selected_sweep ELSE old.dedicated_sweep END,
        dedicated_coverage=CASE WHEN EXCLUDED.dedicated_scope IS NOT NULL THEN EXCLUDED.coverage ELSE old.dedicated_coverage END,
        dedicated_observed_at=COALESCE(EXCLUDED.dedicated_observed_at,old.dedicated_observed_at,
            CASE WHEN old.dedicated_scope=old.observation_scope
                      AND old.dedicated_sweep=old.observation_sweep
                      AND old.selected_source='dedicated'
                      AND old.selected_sweep=old.dedicated_sweep
                 THEN old.selected_observed_at END),
        dedicated_last_complete_at=COALESCE(EXCLUDED.dedicated_last_complete_at,
            CASE WHEN EXCLUDED.dedicated_scope IS NULL OR old.dedicated_scope=EXCLUDED.dedicated_scope
                 THEN COALESCE(old.dedicated_last_complete_at,
                     CASE WHEN old.dedicated_observed_at IS NULL AND old.dedicated_coverage='complete'
                      AND old.dedicated_scope=old.observation_scope
                      AND old.dedicated_sweep=old.observation_sweep
                      AND old.selected_source='dedicated'
                      AND old.selected_sweep=old.dedicated_sweep
                     THEN old.last_complete_at END) END),
        dedicated_scope=CASE WHEN EXCLUDED.dedicated_scope IS NOT NULL THEN EXCLUDED.dedicated_scope ELSE old.dedicated_scope END,
        selected_source=EXCLUDED.selected_source,
        selected_observed_at=EXCLUDED.selected_observed_at,
        selected_sweep=EXCLUDED.selected_sweep,
        observation_scope=EXCLUDED.observation_scope,
        observation_sweep=EXCLUDED.observation_sweep,
        inline_sweep=CASE WHEN EXCLUDED.selected_source='inline' THEN EXCLUDED.selected_sweep ELSE old.inline_sweep END
    WHERE EXCLUDED.selected_sweep<>''
      AND (EXCLUDED.selected_sweep=$12::text
           OR (EXCLUDED.selected_source='dedicated'
               AND old.dedicated_sweep=EXCLUDED.selected_sweep
               AND old.dedicated_scope=EXCLUDED.dedicated_scope
               AND old.observation_scope=EXCLUDED.dedicated_scope
               AND old.payload_source='dedicated'
               AND old.payload_sweep=EXCLUDED.selected_sweep
               AND old.dedicated_coverage='complete'))
      AND (EXCLUDED.selected_source<>'dedicated' OR EXCLUDED.dedicated_scope IS NOT NULL)
      AND (EXCLUDED.coverage<>'complete'
           OR EXCLUDED.selected_observed_at>COALESCE(old.last_complete_at,-1)
           OR (EXCLUDED.selected_source='dedicated'
               AND old.selected_source='inline'
               AND old.selected_sweep=EXCLUDED.selected_sweep
               AND old.inline_sweep=EXCLUDED.selected_sweep
               AND old.coverage='complete'
               AND old.selected_observed_at=COALESCE(old.last_complete_at,-1)
               AND old.payload_source='inline'
               AND old.payload_sweep=EXCLUDED.selected_sweep
               AND EXCLUDED.observed_at=COALESCE(old.last_complete_at,-1)))
      AND (old.observation_sweep<>EXCLUDED.observation_sweep
           OR (old.observation_scope IS NULL AND EXCLUDED.observation_scope IS NULL)
           OR (old.observation_scope IS NOT NULL
               AND old.observation_scope=EXCLUDED.observation_scope))
      AND NOT (EXCLUDED.selected_source='inline'
               AND old.selected_source='dedicated'
               AND old.coverage='complete'
               AND old.dedicated_sweep=EXCLUDED.selected_sweep)
      AND (
          (EXCLUDED.selected_source='dedicated'
           AND old.selected_source='inline'
           AND old.inline_sweep=EXCLUDED.selected_sweep
           AND old.observation_scope=EXCLUDED.dedicated_scope
           AND EXCLUDED.observed_at>=old.observed_at)
          OR (EXCLUDED.selected_source='inline'
              AND old.selected_source='dedicated'
              AND old.dedicated_sweep=EXCLUDED.selected_sweep
              AND old.dedicated_scope=EXCLUDED.observation_scope
               AND old.coverage<>'complete'
               AND EXCLUDED.selected_observed_at>COALESCE(old.selected_observed_at,old.observed_at))
          OR (EXCLUDED.selected_observed_at>COALESCE(old.selected_observed_at,old.observed_at)
              AND EXCLUDED.observed_at>old.observed_at
              AND ((EXCLUDED.coverage='complete'
                    AND EXCLUDED.selected_observed_at>COALESCE(old.last_complete_at,0))
                   OR (EXCLUDED.coverage<>'complete')))
          OR (EXCLUDED.coverage='complete'
              AND EXCLUDED.observation_sweep=$12::text
              AND EXCLUDED.observed_at=old.observed_at
              AND EXCLUDED.observation_sweep=old.observation_sweep
              AND EXCLUDED.observation_scope IS NOT NULL
              AND EXCLUDED.observation_scope=old.observation_scope
              AND EXCLUDED.selected_observed_at>COALESCE(old.selected_observed_at,old.observed_at)
              AND EXCLUDED.selected_observed_at>COALESCE(old.last_complete_at,0))
          OR (EXCLUDED.selected_sweep<>old.selected_sweep
              AND EXCLUDED.selected_observed_at>COALESCE(old.selected_observed_at,old.observed_at)
              AND EXCLUDED.observed_at>=old.observed_at)
      )
    RETURNING account,region,kind,id
)
SELECT i.ordinal FROM input i JOIN accepted a
    ON (i.a,i.r,i.k,i.id)=(a.account,a.region,a.kind,a.id)
ORDER BY i.ordinal";

const HIGH_WATER: &str = "
UPDATE inventory.tag_observations AS old SET observed_at=GREATEST(old.observed_at,$5::bigint)
FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$6::bool[]) u(a,r,k,id,eligible)
WHERE eligible AND (old.account,old.region,old.kind,old.id)=(u.a,u.r,u.k,u.id)";

const PAYLOAD: &str = "
WITH input AS (
    SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[],$7::bigint[],$8::text[])
        u(a,r,k,id,c,s,selected_at,selected_sweep)
)
 UPDATE inventory.tag_observations AS old SET
     last_complete_at=GREATEST(COALESCE(old.last_complete_at,-1),i.selected_at),
     payload_source=i.s,payload_sweep=i.selected_sweep
FROM input i
WHERE (old.account,old.region,old.kind,old.id)=(i.a,i.r,i.k,i.id)
  AND i.c='complete'
  AND old.selected_source=i.s
  AND old.selected_observed_at=i.selected_at
  AND old.selected_sweep=i.selected_sweep
   AND (old.coverage='complete'
        OR (i.s='inline' AND old.coverage<>'complete'
            AND old.dedicated_sweep=i.selected_sweep
            AND old.selected_source='inline'
            AND old.selected_sweep=i.selected_sweep))
   AND ((i.s='inline' AND old.inline_sweep=i.selected_sweep)
       OR (i.s='dedicated' AND old.dedicated_sweep=i.selected_sweep))
     AND (i.selected_at>COALESCE(old.last_complete_at,-1)
        OR (i.s='dedicated'
            AND old.coverage='complete'
            AND old.payload_source='inline'
            AND old.payload_sweep=i.selected_sweep
            AND old.inline_sweep=i.selected_sweep
            AND old.observed_at=COALESCE(old.last_complete_at,-1)))";

const LOAD: &str = "
WITH input AS (
    SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[],$7::bigint[],$8::text[])
        WITH ORDINALITY u(a,r,k,id,c,s,selected_at,selected_sweep,ordinal)
)
SELECT i.ordinal,x.id IS NOT NULL AS present,
       COALESCE((i.c='complete' AND NOT (
           o.selected_source=i.s
           AND o.selected_observed_at=i.selected_at
           AND o.selected_sweep=i.selected_sweep
           AND (o.coverage='complete'
                OR (i.s='inline' AND o.coverage<>'complete'
                    AND o.dedicated_sweep=i.selected_sweep))
           AND ((i.s='inline' AND o.inline_sweep=i.selected_sweep)
                OR (i.s='dedicated' AND o.dedicated_sweep=i.selected_sweep))
           AND o.payload_source=i.s
           AND o.payload_sweep=i.selected_sweep
           AND o.last_complete_at>=i.selected_at
       )), false) AS shadowed,
       t.tag_key,t.tag_value
FROM input i
LEFT JOIN inventory.resources x ON (x.account,x.region,x.kind,x.id)=(i.a,i.r,i.k,i.id)
LEFT JOIN inventory.tag_observations o ON (o.account,o.region,o.kind,o.id)=(i.a,i.r,i.k,i.id)
LEFT JOIN LATERAL (
    SELECT tag_key,tag_value FROM inventory.tags
    WHERE (account,region,kind,id)=(o.account,o.region,o.kind,o.id) AND i.c='complete'
    ORDER BY tag_key COLLATE \"C\" LIMIT 101
) t ON true ORDER BY i.ordinal,t.tag_key COLLATE \"C\"";

#[derive(Clone, Default)]
struct Comparison {
    count: usize,
    changed: bool,
    shadowed: bool,
}

pub(super) async fn persist<'a>(
    tx: &mut Transaction<'_, Postgres>,
    page: &'a PageCommit,
) -> Result<BTreeSet<&'a ResourceKey>, StoreError> {
    if page.tags.is_empty() {
        return Ok(BTreeSet::new());
    }
    let accepted = status(tx, page).await?;
    let accepted_tags = page
        .tags
        .iter()
        .zip(&accepted)
        .filter_map(|(tag, item_accepted)| {
            (*item_accepted && tag.coverage() == TagCoverage::Complete).then_some(tag)
        })
        .collect::<Vec<_>>();
    payload(tx, page, &accepted_tags).await?;
    let mut compared = vec![Comparison::default(); page.tags.len()];
    load(tx, page, &mut compared).await?;
    let selected = page
        .tags
        .iter()
        .zip(&compared)
        .zip(&accepted)
        .filter_map(|((tag, state), item_accepted)| {
            (*item_accepted
                && tag.coverage() == TagCoverage::Complete
                && !state.shadowed
                && (state.changed || state.count != tag.tags().len()))
            .then_some(tag)
        })
        .collect::<Vec<_>>();
    let existing = compared.iter().any(|state| state.count != 0);
    storage::replace(tx, &selected, existing).await?;
    Ok(selected.into_iter().map(TagObservation::resource).collect())
}

const FINISH: &str = "
    INSERT INTO inventory.tag_observations AS old
    (account,region,kind,id,coverage,observed_at,dedicated_sweep,dedicated_coverage,selected_source,selected_observed_at,last_complete_at,selected_sweep,observation_scope,dedicated_scope,observation_sweep,
     dedicated_observed_at,dedicated_last_complete_at)
SELECT account,region,kind,id,$5,$6,$7,$5,'dedicated',$6,
       CASE WHEN $5='complete' THEN $6 END,$7,$8,$8,$7,$6,CASE WHEN $5='complete' THEN $6 END FROM inventory.resources
    WHERE (account,region,kind,id)=($1,$2,$3,$4) AND $8::bytea IS NOT NULL
ON CONFLICT(account,region,kind,id) DO UPDATE SET
    coverage=EXCLUDED.coverage,
    observed_at=GREATEST(old.observed_at,EXCLUDED.observed_at),
    dedicated_sweep=EXCLUDED.dedicated_sweep,
    dedicated_coverage=EXCLUDED.dedicated_coverage,
    dedicated_observed_at=EXCLUDED.dedicated_observed_at,
    dedicated_last_complete_at=COALESCE(EXCLUDED.dedicated_last_complete_at,
        CASE WHEN old.dedicated_scope=EXCLUDED.dedicated_scope
             THEN COALESCE(old.dedicated_last_complete_at,
                 CASE WHEN old.dedicated_observed_at IS NULL AND old.dedicated_coverage='complete'
                  AND old.dedicated_scope=old.observation_scope
                  AND old.dedicated_sweep=old.observation_sweep
                  AND old.selected_source='dedicated'
                  AND old.selected_sweep=old.dedicated_sweep
                 THEN old.last_complete_at END) END),
    selected_source=EXCLUDED.selected_source,
    selected_observed_at=EXCLUDED.selected_observed_at,
    selected_sweep=EXCLUDED.selected_sweep,
    observation_scope=EXCLUDED.observation_scope,
    observation_sweep=EXCLUDED.observation_sweep,
    dedicated_scope=EXCLUDED.dedicated_scope,
    last_complete_at=CASE WHEN EXCLUDED.coverage='complete' THEN EXCLUDED.observed_at ELSE old.last_complete_at END
WHERE EXCLUDED.dedicated_sweep<>''
  AND EXCLUDED.dedicated_sweep=EXCLUDED.observation_sweep
  AND EXCLUDED.observation_sweep=$7::text
  AND EXCLUDED.observed_at>old.observed_at
  AND EXCLUDED.observed_at>COALESCE(old.selected_observed_at,old.observed_at)
  AND (old.observation_sweep<>EXCLUDED.observation_sweep
       OR (old.observation_scope IS NOT NULL
           AND old.observation_scope=EXCLUDED.observation_scope))
  AND EXCLUDED.observed_at>COALESCE(old.last_complete_at,0)
  AND NOT (old.selected_source='dedicated'
           AND old.dedicated_sweep=EXCLUDED.dedicated_sweep
           AND old.coverage<>'complete')";

pub(super) async fn finish(
    tx: &mut Transaction<'_, Postgres>,
    owner: &ResourceKey,
    coverage: TagCoverage,
    item: &ScopeFinish,
) -> Result<(), StoreError> {
    sqlx::query(FINISH)
        .bind(owner.account.as_str())
        .bind(owner.region.as_str())
        .bind(owner.kind.as_str())
        .bind(owner.id.as_str())
        .bind(coverage.as_str())
        .bind(item.observed_at_ms)
        .bind(item.lease.sweep().as_str())
        .bind(dedicated_producer_scope(tx, item.lease.sweep(), &item.lease, owner).await?)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn observation_scopes(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
) -> Result<(Vec<Option<Vec<u8>>>, Vec<Option<Vec<u8>>>), StoreError> {
    let root = match page.lease.scope().parent() {
        None => Some(crate::inventory::work::ownership_scope_bytes(
            page.lease.scope(),
            page.lease.bindings(),
        )?),
        Some(owner) => dedicated_producer_scope(tx, page.lease.sweep(), &page.lease, owner)
            .await?
            .or_else(|| {
                crate::inventory::work::ownership_scope_bytes(
                    page.lease.scope(),
                    page.lease.bindings(),
                )
                .ok()
            }),
    };
    let mut producers: Vec<Option<Vec<u8>>> = Vec::with_capacity(page.tags.len());
    let mut scopes = Vec::with_capacity(page.tags.len());
    let mut cache: std::collections::HashMap<(&ResourceKey, &str), usize> =
        std::collections::HashMap::new();
    for tag in &page.tags {
        scopes.push(root.clone());
        if tag.source() != TagSource::Dedicated {
            producers.push(None);
            continue;
        }
        let sweep_str = tag
            .observed_sweep()
            .map_or_else(|| page.lease.sweep().as_str(), |sweep| sweep.as_str());
        let key = (tag.resource(), sweep_str);
        if let Some(&index) = cache.get(&key) {
            let cached = producers.get(index).cloned().flatten();
            producers.push(cached);
            continue;
        }
        let value = dedicated_producer_scope_for_tag(tx, page, tag).await?;
        cache.insert(key, producers.len());
        producers.push(value);
    }
    Ok((producers, scopes))
}

async fn dedicated_producer_scope_for_tag(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    tag: &TagObservation,
) -> Result<Option<Vec<u8>>, StoreError> {
    if tag.source() != TagSource::Dedicated {
        return Ok(None);
    }
    let sweep = producing_sweep(tag, page.lease.sweep())?;
    if sweep == *page.lease.sweep() {
        if page.lease.scope().parent() != Some(tag.resource()) {
            return Ok(None);
        }
        return dedicated_producer_scope(tx, &sweep, &page.lease, tag.resource()).await;
    }
    persisted_dedicated_scope(tx, tag.resource(), &sweep).await
}

fn producing_sweep(tag: &TagObservation, current: &SweepId) -> Result<SweepId, StoreError> {
    match tag.observed_sweep() {
        Some(sweep) => SweepId::new(sweep.as_str().to_owned()),
        None => Ok(current.clone()),
    }
}

async fn persisted_dedicated_scope(
    tx: &mut Transaction<'_, Postgres>,
    owner: &ResourceKey,
    sweep: &SweepId,
) -> Result<Option<Vec<u8>>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT dedicated_scope FROM inventory.tag_observations \
         WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 \
           AND dedicated_sweep=$5 AND dedicated_coverage='complete' \
           AND selected_source='dedicated' AND selected_sweep=$5 \
           AND dedicated_scope IS NOT NULL \
           AND payload_source='dedicated' AND payload_sweep=$5 \
           AND observation_scope=dedicated_scope",
    )
    .bind(owner.account.as_str())
    .bind(owner.region.as_str())
    .bind(owner.kind.as_str())
    .bind(owner.id.as_str())
    .bind(sweep.as_str())
    .fetch_optional(&mut **tx)
    .await?)
}

async fn dedicated_producer_scope(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    lease: &WorkLease,
    owner: &ResourceKey,
) -> Result<Option<Vec<u8>>, StoreError> {
    if lease.scope().parent() != Some(owner) {
        return Ok(None);
    }
    let child_key = encode_scope(lease.scope())?;
    let Some((_, root_key)) = super::super::load_work_scope_lineage(tx, sweep, &child_key).await?
    else {
        let child_source =
            crate::inventory::work::ownership_scope_bytes(lease.scope(), lease.bindings())?;
        return Ok(sqlx::query_scalar(
            "SELECT scope_key FROM inventory.scope_members WHERE account=$1 AND region=$2 \
             AND child_scope=$3 AND member_id=$4 AND observed_sweep=$5 AND missing_complete<2 \
             ORDER BY scope_key LIMIT 1",
        )
        .bind(owner.account.as_str())
        .bind(owner.region.as_str())
        .bind(&child_source)
        .bind(owner.id.as_str())
        .bind(sweep.as_str())
        .fetch_optional(&mut **tx)
        .await?);
    };
    let root_bindings: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT bindings FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2",
    )
    .bind(sweep.as_str())
    .bind(&root_key)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(present_root_bindings) = root_bindings else {
        return Ok(None);
    };
    let root_scope = crate::inventory::decode_scope_key(&root_key)?;
    let root_source =
        crate::inventory::work::ownership_scope_bytes(&root_scope, &present_root_bindings)?;
    let child_source =
        crate::inventory::work::ownership_scope_bytes(lease.scope(), lease.bindings())?;
    let member_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.scope_members WHERE account=$1 AND region=$2 \
         AND scope_key=$3 AND child_scope=$4 AND member_id=$5 AND observed_sweep=$6 \
         AND missing_complete<2)",
    )
    .bind(owner.account.as_str())
    .bind(owner.region.as_str())
    .bind(&root_source)
    .bind(&child_source)
    .bind(owner.id.as_str())
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if member_exists {
        return Ok(Some(root_source));
    }
    immediate_parent_scope(tx, sweep, owner, &child_source, &root_key).await
}

async fn immediate_parent_scope(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    owner: &ResourceKey,
    child_source: &[u8],
    root_key: &[u8],
) -> Result<Option<Vec<u8>>, StoreError> {
    sqlx::query_scalar(
        "SELECT scope_key FROM inventory.scope_members WHERE account=$1 AND region=$2 \
         AND child_scope=$3 AND member_id=$4 AND observed_sweep=$5 AND missing_complete<2 \
         AND planned_root_scope_key=$6 \
         ORDER BY scope_key LIMIT 1",
    )
    .bind(owner.account.as_str())
    .bind(owner.region.as_str())
    .bind(child_source)
    .bind(owner.id.as_str())
    .bind(sweep.as_str())
    .bind(root_key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(StoreError::from)
}

async fn status(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
) -> Result<Vec<bool>, StoreError> {
    let tags = &page.tags;
    let mut accepted = vec![false; tags.len()];
    if tags.is_empty() {
        return Ok(accepted);
    }
    let keys = Keys::new(tags.iter().map(TagObservation::resource));
    let arrays = observation_arrays(tags.iter(), page);
    let (producer_scopes, observation_scopes) = observation_scopes(tx, page).await?;
    {
        let mut rows = sqlx::query(STATUS)
            .bind(&keys.accounts)
            .bind(&keys.regions)
            .bind(&keys.kinds)
            .bind(&keys.ids)
            .bind(&arrays.coverage)
            .bind(&arrays.sources)
            .bind(&arrays.selected_at)
            .bind(&arrays.selected_sweep)
            .bind(&producer_scopes)
            .bind(&observation_scopes)
            .bind(page.observed_at_ms)
            .bind(page.lease.sweep().as_str())
            .fetch(&mut **tx);
        while let Some(row) = rows.try_next().await? {
            let index = super::resources::ordinal(&row)?;
            let slot = accepted
                .get_mut(index)
                .ok_or(StoreError::Invalid("tag index exceeds bounds"))?;
            *slot = true;
        }
    }
    sqlx::query(HIGH_WATER)
        .bind(&keys.accounts)
        .bind(&keys.regions)
        .bind(&keys.kinds)
        .bind(&keys.ids)
        .bind(page.observed_at_ms)
        .bind(&accepted)
        .execute(&mut **tx)
        .await?;
    Ok(accepted)
}

async fn payload(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    tags: &[&TagObservation],
) -> Result<(), StoreError> {
    if tags.is_empty() {
        return Ok(());
    }
    let keys = Keys::new(tags.iter().map(|tag| tag.resource()));
    let arrays = observation_arrays(tags.iter().copied(), page);
    sqlx::query(PAYLOAD)
        .bind(&keys.accounts)
        .bind(&keys.regions)
        .bind(&keys.kinds)
        .bind(&keys.ids)
        .bind(&arrays.coverage)
        .bind(&arrays.sources)
        .bind(&arrays.selected_at)
        .bind(&arrays.selected_sweep)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn load(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
    compared: &mut [Comparison],
) -> Result<(), StoreError> {
    let keys = Keys::new(page.tags.iter().map(TagObservation::resource));
    let arrays = observation_arrays(page.tags.iter(), page);
    let mut rows = sqlx::query(LOAD)
        .bind(&keys.accounts)
        .bind(&keys.regions)
        .bind(&keys.kinds)
        .bind(&keys.ids)
        .bind(&arrays.coverage)
        .bind(&arrays.sources)
        .bind(&arrays.selected_at)
        .bind(&arrays.selected_sweep)
        .fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        compare(&row, &page.tags, compared)?;
    }
    Ok(())
}

struct ObservationArrays<'a> {
    coverage: Vec<&'static str>,
    sources: Vec<&'static str>,
    selected_at: Vec<i64>,
    selected_sweep: Vec<&'a str>,
}

fn observation_arrays<'a>(
    tags: impl Iterator<Item = &'a TagObservation>,
    page: &'a PageCommit,
) -> ObservationArrays<'a> {
    let (lower, _) = tags.size_hint();
    let mut arrays = ObservationArrays {
        coverage: Vec::with_capacity(lower),
        sources: Vec::with_capacity(lower),
        selected_at: Vec::with_capacity(lower),
        selected_sweep: Vec::with_capacity(lower),
    };
    for tag in tags {
        arrays.coverage.push(tag.coverage().as_str());
        arrays.sources.push(tag.source().as_str());
        arrays
            .selected_at
            .push(tag.observed_at_ms().unwrap_or(page.observed_at_ms));
        arrays.selected_sweep.push(tag.observed_sweep().map_or_else(
            || page.lease.sweep().as_str(),
            inventory_core::inventory::ResourceId::as_str,
        ));
    }
    arrays
}

fn compare(
    row: &PgRow,
    tags: &[TagObservation],
    compared: &mut [Comparison],
) -> Result<(), StoreError> {
    if !row.try_get::<bool, _>("present")? {
        return Err(StoreError::Invalid(
            "tag observation has no persisted resource",
        ));
    }
    let index = super::resources::ordinal(row)?;
    let observation = tags
        .get(index)
        .ok_or(StoreError::Invalid("tag index exceeds bounds"))?;
    let state = compared
        .get_mut(index)
        .ok_or(StoreError::Invalid("tag index exceeds bounds"))?;
    state.shadowed = row.try_get("shadowed")?;
    if observation.coverage() == TagCoverage::Complete && !state.shadowed {
        compare_tag(row, observation, state)?;
    }
    Ok(())
}

fn compare_tag(
    row: &PgRow,
    observation: &TagObservation,
    state: &mut Comparison,
) -> Result<(), StoreError> {
    let key: Option<&str> = row.try_get("tag_key")?;
    let value: Option<&str> = row.try_get("tag_value")?;
    if let Some(pair) = key.zip(value) {
        state.changed |= observation
            .tags()
            .get(state.count)
            .map(|tag| (tag.key(), tag.value()))
            != Some(pair);
        state.count = state
            .count
            .checked_add(1)
            .ok_or(StoreError::Invalid("tag count overflow"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, TagCoverage};

    #[test]
    fn a_foreign_sweep_is_kept_and_an_unusable_one_is_refused()
    -> Result<(), Box<dyn std::error::Error>> {
        let current = SweepId::new("current".to_owned())?;
        let tag = || -> Result<TagObservation, Box<dyn std::error::Error>> {
            let resource = ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::EC2::VPC")?,
                id: ResourceId::parse("vpc-1")?,
            };
            Ok(TagObservation::dedicated(
                resource,
                TagCoverage::Complete,
                Vec::new(),
            )?)
        };
        assert_eq!(producing_sweep(&tag()?, &current)?, current);
        let earlier = tag()?.with_observed_sweep(ResourceId::parse("earlier")?);
        assert_eq!(producing_sweep(&earlier, &current)?.as_str(), "earlier");
        let oversized = tag()?.with_observed_sweep(ResourceId::parse(&"s".repeat(129))?);
        assert!(matches!(
            producing_sweep(&oversized, &current),
            Err(StoreError::Invalid("sweep identifier exceeds bounds"))
        ));
        Ok(())
    }
}
