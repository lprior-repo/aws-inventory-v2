use crate::inventory::work::{ownership_scope_bytes, persisted_scope};
use crate::inventory::{StoreError, SweepId, WorkSpec};
use futures_util::TryStreamExt;
use sqlx::{Postgres, Row, Transaction};
use std::collections::BTreeMap;
const COMPLETE_ROSTER: &str = "SELECT EXISTS(SELECT 1 FROM inventory.sweeps WHERE sweep_id=$1 AND completed=1) AND NOT EXISTS(SELECT 1 FROM work_queue w LEFT JOIN scope_outcomes o USING(sweep_id,scope_key) WHERE w.sweep_id=$1 AND w.generation>0 AND (w.authority_generation<>w.generation OR o.outcome IS DISTINCT FROM 'complete' AND (o.outcome IS DISTINCT FROM 'unobserved' OR o.detail IS DISTINCT FROM $2)))";

// Empty is an explicit identity marker for canonical, non-contextual roots.
// Derived keys are computed by the same Rust encoder used for observations.
// NULL is reserved for older writers; never infer identity from a legacy row.
const AGGREGATE: &str = concat!(
    "WITH authority_work AS MATERIALIZED (",
    "SELECT w.planned_root_scope_key,w.scope_key AS work_scope_key,",
    "coalesce(nullif(w.authority_key,''::bytea),w.scope_key) AS source,",
    "coalesce(o.outcome='complete',false) AS complete,w.authority_complete<>0 AS prefix ",
    "FROM work_queue w LEFT JOIN scope_outcomes o USING (sweep_id,scope_key) ",
    "JOIN inventory.sweep_plan_scopes root ON root.sweep_id=$1 AND root.scope_key=w.planned_root_scope_key ",
    "JOIN inventory.sweep_plans plan ON plan.sweep_id=$1 AND plan.plan_version=1 AND plan.selection_mode='full' AND plan.plan_complete AND plan.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=$1) ",
    "WHERE w.sweep_id=$1 AND w.generation>0 AND w.authority_generation=w.generation ",
    "AND w.authority_key IS NOT NULL ",
    "AND NOT EXISTS(SELECT 1 FROM inventory.sweep_plan_scopes expected ",
    "WHERE expected.sweep_id=$1 AND NOT EXISTS(SELECT 1 FROM work_queue root_work ",
    "JOIN scope_outcomes root_outcome ON root_outcome.sweep_id=root_work.sweep_id AND root_outcome.scope_key=root_work.scope_key ",
    "WHERE root_work.sweep_id=expected.sweep_id AND root_work.scope_key=expected.scope_key ",
    "AND (root_work.generation>0 AND root_work.authority_generation=root_work.generation AND root_outcome.outcome='complete' OR root_work.generation=0 AND root_work.authority_generation=0 AND root_outcome.outcome='unobserved' AND root_outcome.detail=$2)))), ",
    "staged_lookup AS (",
    "INSERT INTO inventory_authority_lookup(planned_root_scope_key,source,work_scope_key,canonical) ",
    "SELECT planned_root_scope_key,source,work_scope_key,true FROM authority_work WHERE complete ",
    "ON CONFLICT DO NOTHING) ",
    "INSERT INTO inventory_complete_authorities(source,complete,prefix) ",
    "SELECT source,bool_and(complete),bool_and(prefix) FROM authority_work GROUP BY source"
);

// Fetch the outcome by primary key for each returned row. The inclusive index
// bound also covers the first page; IS DISTINCT FROM excludes the cursor itself.
const LEGACY_WORK: &str = "SELECT w.scope_key,w.bindings,w.authority_complete,w.planned_root_scope_key, \
    coalesce((SELECT o.outcome FROM scope_outcomes o \
              WHERE o.sweep_id=w.sweep_id AND o.scope_key=w.scope_key),'partial') AS outcome \
    FROM work_queue w WHERE w.sweep_id=$1 AND w.authority_generation=w.generation AND w.generation>0 \
    AND w.authority_key IS NULL AND w.scope_key>=coalesce($2::bytea,''::bytea) AND w.scope_key IS DISTINCT FROM $2 \
    ORDER BY w.scope_key LIMIT 1000";
const MISSES: &str = concat!(
    "UPDATE resource_scopes s SET missing_complete=CASE WHEN s.authority_fingerprint IS DISTINCT FROM $2 THEN 1 WHEN s.missing_complete<2 THEN s.missing_complete+1 ELSE s.missing_complete END,authority_fingerprint=$2,completed_sweep=$1 ",
    "FROM inventory_complete_authorities a ",
    "JOIN inventory_authority_lookup l ON l.source=a.source ",
    "JOIN inventory.sweep_plan_scopes root ON root.sweep_id=$1 AND root.scope_key=l.planned_root_scope_key ",
    "WHERE s.scope_key=a.source AND a.complete AND a.prefix ",
    "AND l.planned_root_scope_key=s.planned_root_scope_key ",
    "AND (l.canonical OR l.work_scope_key=s.work_scope_key) ",
    "AND s.authority_fingerprint IS NOT NULL AND s.planned_root_scope_key IS NOT NULL ",
    "AND s.observed_sweep<>$1 AND s.completed_sweep<>$1 ",
    "AND EXISTS(SELECT 1 FROM inventory.sweep_plans plan WHERE plan.sweep_id=$1 ",
    "AND plan.plan_version=1 AND plan.selection_mode='full' AND plan.plan_complete ",
    "AND plan.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=plan.sweep_id) ",
    "AND plan.authority_fingerprint=$2 ",
    "AND NOT EXISTS(SELECT 1 FROM inventory.sweep_plan_scopes expected WHERE expected.sweep_id=plan.sweep_id ",
    "AND NOT EXISTS(SELECT 1 FROM work_queue root_work JOIN scope_outcomes root_outcome ",
    "ON root_outcome.sweep_id=root_work.sweep_id AND root_outcome.scope_key=root_work.scope_key ",
    "WHERE root_work.sweep_id=expected.sweep_id AND root_work.scope_key=expected.scope_key ",
    "AND (root_work.generation>0 AND root_work.authority_generation=root_work.generation ",
    "AND root_outcome.outcome='complete' OR root_work.generation=0 AND root_work.authority_generation=0 ",
    "AND root_outcome.outcome='unobserved' AND root_outcome.detail=$3))))"
);
const MEMBER_MISSES: &str = concat!(
    "UPDATE inventory.scope_members sm SET missing_complete=CASE WHEN sm.authority_fingerprint IS DISTINCT FROM $2 THEN 1 WHEN sm.missing_complete<2 THEN sm.missing_complete+1 ELSE sm.missing_complete END,authority_fingerprint=$2,completed_sweep=$1 ",
    "FROM inventory_complete_authorities a ",
    "JOIN inventory_authority_lookup l ON l.source=a.source ",
    "JOIN inventory.sweep_plan_scopes root ON root.sweep_id=$1 AND root.scope_key=l.planned_root_scope_key ",
    "WHERE sm.scope_key=a.source AND a.complete AND a.prefix ",
    "AND l.planned_root_scope_key=sm.planned_root_scope_key ",
    "AND (l.canonical OR l.work_scope_key=sm.work_scope_key) ",
    "AND sm.authority_fingerprint IS NOT NULL AND sm.planned_root_scope_key IS NOT NULL ",
    "AND sm.observed_sweep<>$1 AND sm.completed_sweep<>$1 ",
    "AND EXISTS(SELECT 1 FROM inventory.sweep_plans plan WHERE plan.sweep_id=$1 ",
    "AND plan.plan_version=1 AND plan.selection_mode='full' AND plan.plan_complete ",
    "AND plan.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=plan.sweep_id) ",
    "AND plan.authority_fingerprint=$2 ",
    "AND NOT EXISTS(SELECT 1 FROM inventory.sweep_plan_scopes expected WHERE expected.sweep_id=plan.sweep_id ",
    "AND NOT EXISTS(SELECT 1 FROM work_queue root_work JOIN scope_outcomes root_outcome ",
    "ON root_outcome.sweep_id=root_work.sweep_id AND root_outcome.scope_key=root_work.scope_key ",
    "WHERE root_work.sweep_id=expected.sweep_id AND root_work.scope_key=expected.scope_key ",
    "AND (root_work.generation>0 AND root_work.authority_generation=root_work.generation ",
    "AND root_outcome.outcome='complete' OR root_work.generation=0 AND root_work.authority_generation=0 ",
    "AND root_outcome.outcome='unobserved' AND root_outcome.detail=$3))))"
);

async fn validate_completion_roster(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    let complete: bool = sqlx::query_scalar(COMPLETE_ROSTER)
        .bind(sweep.as_str())
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .fetch_one(&mut **tx)
        .await?;
    if !complete {
        return Err(StoreError::Invalid("completion roster is not validated"));
    }
    Ok(())
}

pub(super) async fn stage(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<ValidatedCompletionRoster, StoreError> {
    validate_completion_roster(tx, sweep).await?;
    let history_authoritative = super::retained_history::authority_prefix(tx, sweep).await?;
    sqlx::raw_sql(
        "CREATE TEMP TABLE inventory_complete_authorities(source bytea PRIMARY KEY,complete boolean NOT NULL,prefix boolean NOT NULL) ON COMMIT DROP; \
         CREATE TEMP TABLE inventory_authority_lookup(planned_root_scope_key bytea NOT NULL,source bytea NOT NULL,work_scope_key bytea NOT NULL,canonical boolean NOT NULL,PRIMARY KEY(planned_root_scope_key,source,work_scope_key,canonical)) ON COMMIT DROP",
    )
    .execute(&mut **tx)
    .await?;
    if !history_authoritative {
        return Ok(ValidatedCompletionRoster {
            sweep_id: sweep.as_str().to_owned(),
            authority_fingerprint: None,
            history_authoritative: false,
        });
    }
    sqlx::query(AGGREGATE)
        .bind(sweep.as_str())
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .execute(&mut **tx)
        .await?;
    stage_legacy(tx, sweep).await?;
    let authority_fingerprint =
        crate::inventory::postgres::work::load_full_sweep_plan_authority(tx, sweep).await?;
    Ok(ValidatedCompletionRoster {
        sweep_id: sweep.as_str().to_owned(),
        authority_fingerprint,
        history_authoritative,
    })
}

pub(super) struct ValidatedCompletionRoster {
    sweep_id: String,
    authority_fingerprint: Option<[u8; 32]>,
    history_authoritative: bool,
}

#[cfg(test)]
impl ValidatedCompletionRoster {
    pub(super) fn for_sweep(sweep: &SweepId) -> Self {
        Self {
            sweep_id: sweep.as_str().to_owned(),
            authority_fingerprint: None,
            history_authoritative: false,
        }
    }
}

impl ValidatedCompletionRoster {
    pub(super) fn belongs_to(&self, sweep: &SweepId) -> bool {
        self.sweep_id == sweep.as_str()
    }

    pub(super) fn permits_retirement(&self) -> bool {
        self.history_authoritative && self.authority_fingerprint.is_some()
    }
}

#[derive(Default)]
struct LegacyLookup {
    roots: Vec<Vec<u8>>,
    work_scopes: Vec<Vec<u8>>,
    sources: Vec<Vec<u8>>,
}

fn push_legacy_lookup(
    lookup: &mut LegacyLookup,
    root: Option<Vec<u8>>,
    work_scope: Vec<u8>,
    source: &[u8],
    complete: bool,
) {
    if !complete {
        return;
    }
    let Some(root) = root else {
        return;
    };
    lookup.roots.push(root);
    lookup.work_scopes.push(work_scope);
    lookup.sources.push(source.to_vec());
}

async fn stage_legacy(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    // Older rows can share an authority with new rows. The conflict merge
    // below ANDs both flags across all batches, including the SQL reduction.
    let mut after: Option<Vec<u8>> = None;
    loop {
        let mut authorities = BTreeMap::new();
        let mut lookup = LegacyLookup::default();
        let mut last = None;
        let mut rows = sqlx::query(LEGACY_WORK)
            .bind(sweep.as_str())
            .bind(after.as_deref())
            .fetch(&mut **tx);
        while let Some(row) = rows.try_next().await? {
            let work_scope: Vec<u8> = row.try_get("scope_key")?;
            let scope = persisted_scope(&work_scope)?;
            let source = ownership_scope_bytes(&scope, row.try_get("bindings")?)?;
            let complete = row.try_get::<&str, _>("outcome")? == "complete";
            let prefix = row.try_get::<i64, _>("authority_complete")? != 0;
            let root: Option<Vec<u8>> = row.try_get("planned_root_scope_key")?;
            push_legacy_lookup(&mut lookup, root, work_scope, &source, complete);
            reduce(&mut authorities, source, complete, prefix);
            last = Some(row);
        }
        drop(rows);
        let Some(row) = last else {
            break;
        };
        after = Some(row.try_get("scope_key")?);
        drop(row);
        insert(tx, &authorities).await?;
        insert_lookup(tx, &lookup).await?;
    }
    Ok(())
}

fn reduce(
    authorities: &mut BTreeMap<Vec<u8>, (bool, bool)>,
    source: Vec<u8>,
    complete: bool,
    prefix: bool,
) {
    authorities
        .entry(source)
        .and_modify(|all| {
            all.0 &= complete;
            all.1 &= prefix;
        })
        .or_insert((complete, prefix));
}

async fn insert_lookup(
    tx: &mut Transaction<'_, Postgres>,
    lookup: &LegacyLookup,
) -> Result<(), StoreError> {
    if lookup.roots.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO inventory_authority_lookup(planned_root_scope_key,source,work_scope_key,canonical) \
         SELECT root,source,scope,false FROM UNNEST($1::bytea[],$2::bytea[],$3::bytea[]) u(root,scope,source) \
         ON CONFLICT DO NOTHING",
    )
    .bind(&lookup.roots)
    .bind(&lookup.work_scopes)
    .bind(&lookup.sources)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    authorities: &BTreeMap<Vec<u8>, (bool, bool)>,
) -> Result<(), StoreError> {
    let sources: Vec<_> = authorities.keys().map(Vec::as_slice).collect();
    let complete: Vec<_> = authorities
        .values()
        .map(|(complete, _)| *complete)
        .collect();
    let prefix: Vec<_> = authorities.values().map(|(_, prefix)| *prefix).collect();
    sqlx::query("INSERT INTO inventory_complete_authorities SELECT * FROM UNNEST($1::bytea[],$2::boolean[],$3::boolean[]) ON CONFLICT(source) DO UPDATE SET complete=inventory_complete_authorities.complete AND EXCLUDED.complete,prefix=inventory_complete_authorities.prefix AND EXCLUDED.prefix")
        .bind(sources).bind(complete).bind(prefix).execute(&mut **tx).await?;
    Ok(())
}

pub(super) async fn misses(
    tx: &mut Transaction<'_, Postgres>,
    roster: &ValidatedCompletionRoster,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    if !roster.belongs_to(sweep) {
        return Err(StoreError::Invalid(
            "completion roster belongs to another sweep",
        ));
    }
    if !roster.history_authoritative {
        return Ok(());
    }
    let Some(authority_fingerprint) = roster.authority_fingerprint else {
        return Ok(());
    };
    sqlx::query(MISSES)
        .bind(sweep.as_str())
        .bind(authority_fingerprint.as_slice())
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn member_misses(
    tx: &mut Transaction<'_, Postgres>,
    roster: &ValidatedCompletionRoster,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    if !roster.belongs_to(sweep) {
        return Err(StoreError::Invalid(
            "completion roster belongs to another sweep",
        ));
    }
    if !roster.history_authoritative {
        return Ok(());
    }
    let Some(authority_fingerprint) = roster.authority_fingerprint else {
        return Ok(());
    };
    sqlx::query(MEMBER_MISSES)
        .bind(sweep.as_str())
        .bind(authority_fingerprint.as_slice())
        .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
