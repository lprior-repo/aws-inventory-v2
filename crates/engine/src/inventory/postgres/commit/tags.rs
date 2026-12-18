mod storage;

use super::keys::Keys;
use crate::inventory::{PageCommit, ScopeFinish, StoreError, TagCoverage, TagObservation};
use crate::inventory::work::transitions::encode_scope;
use futures_util::TryStreamExt;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeSet;

const LOAD: &str = "
WITH input AS (
    SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::text[],$5::text[],$6::text[])
        WITH ORDINALITY u(a,r,k,id,c,s,ordinal)
), accepted AS (
    INSERT INTO tag_observations AS old
        (account,region,kind,id,coverage,observed_at,last_complete_at,observation_sweep,observation_scope,dedicated_sweep,dedicated_coverage,dedicated_scope,dedicated_observed_at,dedicated_last_complete_at)
    SELECT i.a,i.r,i.k,i.id,i.c,$7::bigint,CASE WHEN i.c='complete' THEN $7::bigint END,$8::text,$9::bytea,
        CASE WHEN i.s='dedicated' THEN $8::text ELSE '' END,
        CASE WHEN i.s='dedicated' THEN i.c ELSE '' END,
        CASE WHEN i.s='dedicated' THEN $9::bytea END,
        CASE WHEN i.s='dedicated' THEN $7::bigint END,
        CASE WHEN i.s='dedicated' AND i.c='complete' THEN $7::bigint END
    FROM input i JOIN resources x ON (x.account,x.region,x.kind,x.id)=(i.a,i.r,i.k,i.id)
    ON CONFLICT(account,region,kind,id) DO UPDATE SET
        coverage=CASE WHEN EXCLUDED.dedicated_coverage='' AND old.observation_sweep=$8 AND old.observation_scope=$9 AND old.dedicated_sweep=$8 AND old.dedicated_scope=$9
            THEN old.dedicated_coverage ELSE EXCLUDED.coverage END,
        observed_at=EXCLUDED.observed_at,
        last_complete_at=COALESCE(EXCLUDED.last_complete_at,old.last_complete_at),
        observation_sweep=EXCLUDED.observation_sweep,
        observation_scope=EXCLUDED.observation_scope,
        dedicated_sweep=CASE WHEN EXCLUDED.dedicated_coverage<>'' THEN $8
            WHEN old.observation_sweep=$8 AND old.observation_scope=$9 THEN old.dedicated_sweep ELSE '' END,
        dedicated_coverage=CASE WHEN EXCLUDED.dedicated_coverage<>'' THEN EXCLUDED.dedicated_coverage
            WHEN old.observation_sweep=$8 AND old.observation_scope=$9 THEN old.dedicated_coverage ELSE '' END,
        dedicated_scope=CASE WHEN EXCLUDED.dedicated_coverage<>'' THEN EXCLUDED.dedicated_scope
            WHEN old.observation_sweep=$8 AND old.observation_scope=$9 THEN old.dedicated_scope ELSE NULL END,
        dedicated_observed_at=CASE WHEN EXCLUDED.dedicated_coverage<>'' THEN EXCLUDED.dedicated_observed_at
            WHEN old.observation_sweep=$8 AND old.observation_scope=$9 THEN old.dedicated_observed_at ELSE NULL END,
        dedicated_last_complete_at=CASE WHEN EXCLUDED.dedicated_coverage<>'' THEN COALESCE(EXCLUDED.dedicated_last_complete_at,old.dedicated_last_complete_at)
            WHEN old.observation_sweep=$8 AND old.observation_scope=$9 THEN old.dedicated_last_complete_at ELSE NULL END
    WHERE EXCLUDED.dedicated_coverage<>'' OR old.observation_sweep<>$8 OR old.observation_scope IS DISTINCT FROM $9 OR old.dedicated_sweep<>$8 OR old.dedicated_coverage<>'complete'
    RETURNING account,region,kind,id
)
SELECT i.ordinal,x.id IS NOT NULL AS present,c.id IS NULL AS shadowed,t.tag_key,t.tag_value
FROM input i
LEFT JOIN resources x ON (x.account,x.region,x.kind,x.id)=(i.a,i.r,i.k,i.id)
LEFT JOIN accepted c ON (c.account,c.region,c.kind,c.id)=(i.a,i.r,i.k,i.id)
LEFT JOIN LATERAL (
    SELECT tag_key,tag_value FROM tags
    WHERE (account,region,kind,id)=(c.account,c.region,c.kind,c.id) AND i.c='complete'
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
    let mut compared = vec![Comparison::default(); page.tags.len()];
    load(tx, page, &mut compared).await?;
    let selected = selected(&page.tags, &compared);
    // Only complete, unshadowed observations can enter the selected set.
    // The same locked read also tells us when there is nothing to delete.
    let existing = compared.iter().any(|state| state.count != 0);
    storage::replace(tx, &selected, existing).await?;
    Ok(selected.into_iter().map(TagObservation::resource).collect())
}

// Terminal work can settle after a newer tag read. Retain that newer observation,
// and leave last_complete_at and tag rows untouched on every non-complete finish.
const FINISH: &str = "
INSERT INTO tag_observations AS old
    (account,region,kind,id,coverage,observed_at,observation_sweep,observation_scope,dedicated_sweep,dedicated_coverage,dedicated_scope,dedicated_observed_at,dedicated_last_complete_at)
SELECT account,region,kind,id,$5,$6,$7,$8,$7,$5,$8,$6,CASE WHEN $5='complete' THEN $6 END FROM resources
WHERE (account,region,kind,id)=($1,$2,$3,$4)
ON CONFLICT(account,region,kind,id) DO UPDATE SET
    coverage=EXCLUDED.coverage,observed_at=EXCLUDED.observed_at,
    observation_sweep=EXCLUDED.observation_sweep,observation_scope=EXCLUDED.observation_scope,
    dedicated_sweep=EXCLUDED.dedicated_sweep,dedicated_coverage=EXCLUDED.dedicated_coverage,
    dedicated_scope=EXCLUDED.dedicated_scope,dedicated_observed_at=EXCLUDED.dedicated_observed_at,
    dedicated_last_complete_at=COALESCE(EXCLUDED.dedicated_last_complete_at,old.dedicated_last_complete_at)
WHERE old.observed_at<EXCLUDED.observed_at";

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
        .bind(encode_scope(item.lease.scope())?)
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
    let coverage: Vec<_> = page
        .tags
        .iter()
        .map(|tags| tags.coverage().as_str())
        .collect();
    let sources: Vec<_> = page
        .tags
        .iter()
        .map(|tags| tags.source().as_str())
        .collect();
    let mut rows = sqlx::query(LOAD)
        .bind(&keys.accounts)
        .bind(&keys.regions)
        .bind(&keys.kinds)
        .bind(&keys.ids)
        .bind(coverage)
        .bind(sources)
        .bind(page.observed_at_ms)
        .bind(page.lease.sweep().as_str())
        .bind(encode_scope(page.lease.scope())?)
        .fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        compare(&row, &page.tags, compared)?;
    }
    Ok(())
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

fn selected<'a>(tags: &'a [TagObservation], compared: &[Comparison]) -> Vec<&'a TagObservation> {
    tags.iter()
        .zip(compared)
        .filter(|(tags, state)| {
            tags.coverage() == TagCoverage::Complete
                && !state.shadowed
                && (state.changed || state.count != tags.tags().len())
        })
        .map(|(tags, _)| tags)
        .collect()
}
