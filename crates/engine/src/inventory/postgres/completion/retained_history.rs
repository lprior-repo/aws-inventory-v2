use crate::inventory::{StoreError, SweepId, SweepPlan, WorkSpec};
use futures_util::TryStreamExt;
use inventory_core::inventory::AccountId;
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};

#[cfg(test)]
mod tests;

pub(in crate::inventory::postgres) async fn record_legacy_plan_start(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
) -> Result<(), StoreError> {
    let partition = legacy_partition(tx, sweep, account).await?;
    if legacy_sequence(tx, sweep).await?.is_some() {
        return validate_legacy_plan_start(tx, sweep, account).await;
    }
    let sequence = allocate_sequence(tx, sweep, account, &partition).await?;
    sqlx::query(
        "INSERT INTO inventory.retained_sweeps( \
            sweep_id,account,partition,sequence,plan_version,selection_mode, \
            catalog_digest,authority_fingerprint,plan_complete,planned_count, \
            selected_accounts,selected_regions,selected_services,selected_operations,status) \
         VALUES($1,$2,$3,$4,0,'legacy',NULL,NULL,FALSE,0,'{}','{}','{}','{}','legacy')",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(&partition)
    .bind(sequence)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(in crate::inventory::postgres) async fn validate_legacy_plan_start(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
) -> Result<(), StoreError> {
    let partition = legacy_partition(tx, sweep, account).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.retained_sweeps \
         WHERE sweep_id=$1 AND account=$2 AND partition=$3 \
           AND status IN('legacy','incomplete') AND selection_mode='legacy' \
           AND catalog_digest IS NULL AND authority_fingerprint IS NULL)",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(partition)
    .fetch_one(&mut **tx)
    .await?;
    if !exists {
        return Err(StoreError::Invalid(
            "legacy retained plan start does not match",
        ));
    }
    Ok(())
}

async fn legacy_partition(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
) -> Result<String, StoreError> {
    sqlx::query_scalar(
        "SELECT partition FROM inventory.sweeps WHERE sweep_id=$1 AND account=$2 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::Invalid("legacy sweep manifest is missing"))
}

async fn legacy_sequence(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<Option<i64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT sequence FROM inventory.retained_sweeps WHERE sweep_id=$1 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .fetch_optional(&mut **tx)
    .await?)
}

pub(in crate::inventory::postgres) async fn record_plan_start(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
) -> Result<(), StoreError> {
    validate_plan_binding(account, plan)?;
    if !persisted_plan_matches(tx, sweep, account, plan).await? {
        return Err(StoreError::Invalid(
            "retained plan start differs from persisted plan",
        ));
    }
    if let Some(sequence) = existing_sequence(tx, sweep).await? {
        return validate_existing_sequence(tx, sweep, account, plan, sequence).await;
    }
    let sequence =
        allocate_sequence(tx, sweep, account, plan.selection().partition().as_str()).await?;
    insert_history_header(tx, sweep, account, plan, sequence).await?;
    insert_expected_roots(tx, sweep, plan.encoded_scopes()).await?;
    if plan.selection().mode() == crate::inventory::SweepSelectionMode::Full {
        establish_baseline(tx, sweep, account, plan.selection().partition().as_str()).await?;
    }
    Ok(())
}

async fn establish_baseline(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    partition: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE inventory.retained_sweep_lineages SET history_trusted=TRUE \
         WHERE account=$1 AND partition=$2 AND NOT history_trusted \
           AND NOT EXISTS(SELECT 1 FROM inventory.sweeps manifest \
               WHERE manifest.account=$1 AND manifest.partition=$2 \
                 AND manifest.sweep_id<>$3 AND manifest.completed=0 \
                 AND NOT EXISTS(SELECT 1 FROM inventory.retained_sweeps recorded \
                     WHERE recorded.sweep_id=manifest.sweep_id))",
    )
    .bind(account.as_str())
    .bind(partition)
    .bind(sweep.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(in crate::inventory::postgres) async fn validate_plan_start(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
) -> Result<(), StoreError> {
    validate_plan_binding(account, plan)?;
    if !persisted_plan_matches(tx, sweep, account, plan).await? {
        return Err(StoreError::Invalid(
            "retained plan start differs from persisted plan",
        ));
    }
    let Some(sequence) = existing_sequence(tx, sweep).await? else {
        return Err(StoreError::Invalid("retained plan start is missing"));
    };
    validate_existing_sequence(tx, sweep, account, plan, sequence).await
}

fn validate_plan_binding(account: &AccountId, plan: &SweepPlan) -> Result<(), StoreError> {
    let bytes = plan
        .encoded_scopes()
        .iter()
        .try_fold(0_usize, |total, key| total.checked_add(key.len()));
    if plan.selection().selected_accounts().first() != Some(account)
        || plan.planned_count() > crate::inventory::MAX_SWEEP_PLAN_SCOPES
        || bytes.is_none_or(|total| total > crate::inventory::MAX_SWEEP_PLAN_BYTES)
    {
        return Err(StoreError::Invalid("retained sweep plan exceeds bounds"));
    }
    Ok(())
}

async fn persisted_plan_matches(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
) -> Result<bool, StoreError> {
    let selection = plan.selection();
    let roots: Vec<&[u8]> = plan.encoded_scopes().iter().map(Vec::as_slice).collect();
    let count = i64::try_from(plan.planned_count())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    let matched: Option<bool> = sqlx::query_scalar(
        "SELECT s.account=$2 AND s.partition=$3 AND p.plan_version=$4 \
         AND p.selection_mode=$5 AND p.catalog_digest=$6 AND p.authority_fingerprint=$7 \
         AND p.plan_complete AND p.planned_count=$8 \
         AND p.selected_accounts=$9::text[] AND p.selected_regions=$10::text[] \
         AND p.selected_services=$11::text[] AND p.selected_operations=$12::text[] \
         AND (SELECT count(*) FROM inventory.sweep_plan_scopes WHERE sweep_id=$1)=$8 \
         AND NOT EXISTS( \
             (SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 \
              EXCEPT SELECT scope_key FROM UNNEST($13::bytea[]) AS scope_key) \
             UNION ALL \
             (SELECT scope_key FROM UNNEST($13::bytea[]) AS scope_key \
              EXCEPT SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1)) \
         FROM inventory.sweeps s JOIN inventory.sweep_plans p USING(sweep_id) \
         WHERE s.sweep_id=$1 AND s.account=$2 FOR UPDATE OF s,p",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(selection.partition().as_str())
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(selection.mode().as_str())
    .bind(plan.catalog_digest().as_slice())
    .bind(plan.authority_fingerprint().as_slice())
    .bind(count)
    .bind(plan.selected_accounts())
    .bind(plan.selected_regions())
    .bind(plan.selected_services())
    .bind(plan.selected_operations())
    .bind(roots)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(matched == Some(true))
}

async fn existing_sequence(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<Option<i64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT sequence FROM inventory.retained_sweeps WHERE sweep_id=$1 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .fetch_optional(&mut **tx)
    .await?)
}

async fn validate_existing_sequence(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
    sequence: i64,
) -> Result<(), StoreError> {
    let matched: Option<bool> = sqlx::query_scalar(
        "SELECT account=$2 AND partition=$3 AND plan_version=$4 \
         AND selection_mode=$5 AND catalog_digest=$6 AND authority_fingerprint=$7 \
         AND plan_complete AND planned_count=$8 AND selected_accounts=$9::text[] \
         AND selected_regions=$10::text[] AND selected_services=$11::text[] \
         AND selected_operations=$12::text[] AND status IN('open','authoritative','selected','failed') \
         FROM inventory.retained_sweeps WHERE sweep_id=$1 AND sequence=$13 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(plan.selection().partition().as_str())
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(plan.selection().mode().as_str())
    .bind(plan.catalog_digest().as_slice())
    .bind(plan.authority_fingerprint().as_slice())
    .bind(i64::try_from(plan.planned_count())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?)
    .bind(plan.selected_accounts())
    .bind(plan.selected_regions())
    .bind(plan.selected_services())
    .bind(plan.selected_operations())
    .bind(sequence)
    .fetch_optional(&mut **tx)
    .await?;
    if matched != Some(true) || !roots_match(tx, sweep, plan.encoded_scopes()).await? {
        return Err(StoreError::Invalid(
            "retained plan replay differs from original",
        ));
    }
    Ok(())
}

async fn allocate_sequence(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    partition: &str,
) -> Result<i64, StoreError> {
    sqlx::query(
        "INSERT INTO inventory.retained_sweep_lineages(account,partition,last_sequence,history_trusted) \
         SELECT $1,$2,0,NOT EXISTS(SELECT 1 FROM inventory.sweeps \
             WHERE account=$1 AND partition=$2 AND sweep_id<>$3) \
         ON CONFLICT(account,partition) DO NOTHING",
    )
    .bind(account.as_str())
    .bind(partition)
    .bind(sweep.as_str())
    .execute(&mut **tx)
    .await?;
    let current: i64 = sqlx::query_scalar(
        "SELECT last_sequence FROM inventory.retained_sweep_lineages \
         WHERE account=$1 AND partition=$2 FOR UPDATE",
    )
    .bind(account.as_str())
    .bind(partition)
    .fetch_one(&mut **tx)
    .await?;
    let next = current
        .checked_add(1)
        .ok_or(StoreError::Invalid("retained sweep sequence overflow"))?;
    sqlx::query(
        "UPDATE inventory.retained_sweep_lineages SET last_sequence=$3 \
         WHERE account=$1 AND partition=$2",
    )
    .bind(account.as_str())
    .bind(partition)
    .bind(next)
    .execute(&mut **tx)
    .await?;
    Ok(next)
}

async fn insert_history_header(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
    sequence: i64,
) -> Result<(), StoreError> {
    let selection = plan.selection();
    sqlx::query(
        "INSERT INTO inventory.retained_sweeps( \
            sweep_id,account,partition,sequence,plan_version,selection_mode, \
            catalog_digest,authority_fingerprint,plan_complete,planned_count, \
            selected_accounts,selected_regions,selected_services,selected_operations,status) \
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,TRUE,$9,$10,$11,$12,$13, \
            CASE WHEN $6='full' THEN 'open' ELSE 'selected' END)",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(selection.partition().as_str())
    .bind(sequence)
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(selection.mode().as_str())
    .bind(plan.catalog_digest().as_slice())
    .bind(plan.authority_fingerprint().as_slice())
    .bind(
        i64::try_from(plan.planned_count())
            .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?,
    )
    .bind(plan.selected_accounts())
    .bind(plan.selected_regions())
    .bind(plan.selected_services())
    .bind(plan.selected_operations())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_expected_roots(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    roots: &[Vec<u8>],
) -> Result<(), StoreError> {
    for chunk in roots.chunks(1_000) {
        let keys: Vec<&[u8]> = chunk.iter().map(Vec::as_slice).collect();
        sqlx::query(
            "INSERT INTO inventory.retained_sweep_roots(sweep_id,root_scope_key) \
             SELECT $1,root_scope_key FROM UNNEST($2::bytea[]) AS root_scope_key",
        )
        .bind(sweep.as_str())
        .bind(keys)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn roots_match(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    roots: &[Vec<u8>],
) -> Result<bool, StoreError> {
    let expected_count =
        i64::try_from(roots.len()).map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    let keys: Vec<&[u8]> = roots.iter().map(Vec::as_slice).collect();
    Ok(sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM inventory.retained_sweep_roots WHERE sweep_id=$1)=$2 \
         AND NOT EXISTS( \
         (SELECT root_scope_key FROM inventory.retained_sweep_roots WHERE sweep_id=$1 \
          EXCEPT SELECT root_scope_key FROM UNNEST($3::bytea[]) AS root_scope_key) \
         UNION ALL \
         (SELECT root_scope_key FROM UNNEST($3::bytea[]) AS root_scope_key \
          EXCEPT SELECT root_scope_key FROM inventory.retained_sweep_roots WHERE sweep_id=$1))",
    )
    .bind(sweep.as_str())
    .bind(expected_count)
    .bind(keys)
    .fetch_one(&mut **tx)
    .await?)
}

pub(in crate::inventory::postgres) async fn close_superseded(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    at: i64,
) -> Result<(), StoreError> {
    let superseded: Vec<String> = sqlx::query_scalar(
        "SELECT older.sweep_id FROM inventory.retained_sweeps current \
         JOIN inventory.retained_sweeps older \
           ON older.account=current.account AND older.partition=current.partition \
              AND older.sequence<current.sequence \
         WHERE current.sweep_id=$1 AND NOT older.terminalized \
           AND NOT EXISTS(SELECT 1 FROM inventory.work_queue w WHERE w.sweep_id=older.sweep_id) \
         ORDER BY older.sequence",
    )
    .bind(sweep.as_str())
    .fetch_all(&mut **tx)
    .await?;
    for older in superseded {
        record_terminal(tx, &SweepId::new(older)?, at).await?;
    }
    Ok(())
}

pub(super) async fn authority_prefix(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS( \
         SELECT 1 FROM inventory.retained_sweeps current \
         JOIN inventory.sweeps current_manifest USING(sweep_id) \
         JOIN inventory.retained_sweep_lineages lineage \
           ON lineage.account=current.account AND lineage.partition=current.partition \
         WHERE current.sweep_id=$1 AND current.plan_version=1 \
           AND current.selection_mode='full' AND current.status='authoritative' \
           AND current.terminalized AND lineage.history_trusted \
           AND (SELECT count(*) FROM inventory.retained_sweeps prior \
                WHERE prior.account=current.account AND prior.partition=current.partition \
                  AND prior.sequence<=current.sequence)=current.sequence \
           AND NOT EXISTS(SELECT 1 FROM inventory.retained_sweeps prior \
                WHERE prior.account=current.account AND prior.partition=current.partition \
                  AND prior.sequence<=current.sequence \
                  AND (NOT prior.terminalized OR prior.status NOT IN('authoritative','failed','selected') \
                      AND NOT (prior.status='incomplete' AND prior.selection_mode='legacy'))) \
           AND NOT EXISTS(SELECT 1 FROM inventory.sweeps manifest \
                WHERE manifest.account=current.account AND manifest.partition=current.partition \
                  AND manifest.started_at<current_manifest.started_at AND manifest.completed=0 \
                  AND NOT EXISTS(SELECT 1 FROM inventory.retained_sweeps prior \
                      WHERE prior.sweep_id=manifest.sweep_id)) \
         )",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?)
}

pub(in crate::inventory::postgres) async fn record_terminal(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    at: i64,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE inventory.sweeps SET resources_observed_distinct=(SELECT count(*) FROM (\
             SELECT DISTINCT account,region,kind,id FROM inventory.resource_scopes \
             WHERE observed_sweep=$1) r) \
         WHERE sweep_id=$1 AND resources_observed_distinct<0",
    )
    .bind(sweep.as_str())
    .execute(&mut **tx)
    .await?;
    let terminalized: Option<bool> = sqlx::query_scalar(
        "SELECT terminalized FROM inventory.retained_sweeps WHERE sweep_id=$1 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    let Some(present_terminalized) = terminalized else {
        return Ok(());
    };
    if present_terminalized {
        return Ok(());
    }
    persist_terminal_scope_outcomes(tx, sweep).await?;
    persist_root_coverage(tx, sweep).await?;
    let (scope_outcome_count, scope_outcome_digest) = outcome_seal(tx, sweep).await?;
    let decision = terminal_decision(tx, sweep).await?;
    let Some((mode, complete)) = decision else {
        return Err(StoreError::Invalid("retained terminal sweep is missing"));
    };
    let status = terminal_status(&mode, complete);
    sqlx::query(
        "UPDATE inventory.retained_sweeps SET status=$2,terminalized=TRUE,terminal_at=$3, \
            scope_outcome_count=$4,scope_outcome_digest=$5 \
         WHERE sweep_id=$1 AND terminalized=FALSE",
    )
    .bind(sweep.as_str())
    .bind(status)
    .bind(at)
    .bind(scope_outcome_count)
    .bind(scope_outcome_digest.as_slice())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn terminal_decision(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<Option<(String, bool)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT p.selection_mode, \
         s.completed=1 AND p.plan_complete AND p.plan_version=$2 \
         AND p.planned_count=(SELECT count(*) FROM inventory.retained_sweep_roots r WHERE r.sweep_id=$1) \
         AND NOT EXISTS(SELECT 1 FROM inventory.retained_sweep_roots r \
             WHERE r.sweep_id=$1 AND (NOT r.queue_present OR NOT r.terminal OR r.outcome IS DISTINCT FROM 'complete')) \
         AND (SELECT count(*) FROM inventory.retained_sweep_scope_outcomes o WHERE o.sweep_id=$1) \
             =(SELECT count(*) FROM inventory.work_queue w WHERE w.sweep_id=$1) \
         AND NOT EXISTS(SELECT 1 FROM inventory.retained_sweep_scope_outcomes o \
             LEFT JOIN inventory.retained_sweep_roots r \
               ON r.sweep_id=o.sweep_id AND r.root_scope_key=o.root_scope_key \
             LEFT JOIN inventory.scope_outcomes actual_outcome \
               ON actual_outcome.sweep_id=o.sweep_id AND actual_outcome.scope_key=o.scope_key \
             WHERE o.sweep_id=$1 AND (o.queue_state<>2 OR r.root_scope_key IS NULL OR \
                 CASE WHEN o.scope_key=r.root_scope_key THEN NOT ( \
                     o.generation>0 AND o.authority_generation=o.generation \
                     AND o.outcome='complete' OR o.generation=0 AND o.authority_generation=0 \
                     AND o.outcome='unobserved' AND actual_outcome.outcome='unobserved' \
                     AND actual_outcome.detail=$3) \
                 ELSE NOT ( \
                     o.generation>0 AND o.authority_generation=o.generation \
                     AND o.outcome='complete' OR \
                     o.outcome='unobserved' AND actual_outcome.outcome='unobserved' \
                     AND actual_outcome.detail=$3 AND ( \
                         o.generation=0 AND o.authority_generation=0 OR \
                         o.generation>0 AND o.authority_generation=o.generation)) \
                 END)) \
         AND EXISTS(SELECT 1 FROM inventory.sweep_plans actual \
             WHERE actual.sweep_id=$1 AND actual.plan_version=p.plan_version \
               AND actual.selection_mode=p.selection_mode \
               AND actual.catalog_digest=p.catalog_digest \
               AND actual.authority_fingerprint=p.authority_fingerprint \
               AND actual.plan_complete=p.plan_complete \
               AND actual.planned_count=p.planned_count \
               AND actual.selected_accounts=p.selected_accounts \
               AND actual.selected_regions=p.selected_regions \
               AND actual.selected_services=p.selected_services \
               AND actual.selected_operations=p.selected_operations \
               AND (SELECT count(*) FROM inventory.sweep_plan_scopes WHERE sweep_id=$1)=p.planned_count \
               AND NOT EXISTS( \
                 (SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 \
                  EXCEPT SELECT root_scope_key FROM inventory.retained_sweep_roots WHERE sweep_id=$1) \
                 UNION ALL \
                 (SELECT root_scope_key FROM inventory.retained_sweep_roots WHERE sweep_id=$1 \
                  EXCEPT SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1))) \
         FROM inventory.retained_sweeps p JOIN inventory.sweeps s USING(sweep_id) \
         WHERE p.sweep_id=$1 FOR UPDATE OF p,s",
    )
    .bind(sweep.as_str())
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
    .fetch_optional(&mut **tx)
    .await?)
}

fn terminal_status(mode: &str, complete: bool) -> &'static str {
    if mode == "selected" {
        return "selected";
    }
    if mode == "legacy" {
        return "incomplete";
    }
    if complete {
        return "authoritative";
    }
    "failed"
}

async fn outcome_seal(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(i64, [u8; 32]), StoreError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.retained_sweep_scope_outcomes WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    let mut digest = Sha256::new();
    digest.update(b"aws-inventory/retained-sweep-outcomes/v1\0");
    digest.update(count.to_be_bytes());
    let rows = sqlx::query(
        "SELECT scope_key,root_scope_key,queue_state,generation,authority_generation,outcome \
         FROM inventory.retained_sweep_scope_outcomes WHERE sweep_id=$1 ORDER BY scope_key",
    )
    .bind(sweep.as_str())
    .fetch(&mut **tx);
    let (remaining, inner_digest) = rows
        .map_err(StoreError::from)
        .try_fold(
            (count, digest),
            |(remaining, mut item_digest), row| async move {
                seal_outcome(&mut item_digest, &row)?;
                let inner_remaining = remaining.checked_sub(1).ok_or(StoreError::Invalid(
                    "retained sweep outcome count exceeds bounds",
                ))?;
                Ok((inner_remaining, item_digest))
            },
        )
        .await?;
    if remaining != 0 {
        return Err(StoreError::Invalid(
            "retained sweep outcomes changed during sealing",
        ));
    }
    Ok((count, inner_digest.finalize().into()))
}

fn seal_outcome(digest: &mut Sha256, row: &sqlx::postgres::PgRow) -> Result<(), StoreError> {
    let scope: &[u8] = row.try_get("scope_key")?;
    hash_sealed_bytes(digest, scope)?;
    let root: Option<&[u8]> = row.try_get("root_scope_key")?;
    match root {
        Some(present_root) => {
            digest.update([1]);
            hash_sealed_bytes(digest, present_root)?;
        }
        None => digest.update([0]),
    }
    let queue_state: i64 = row.try_get("queue_state")?;
    let generation: i64 = row.try_get("generation")?;
    let authority_generation: i64 = row.try_get("authority_generation")?;
    digest.update(queue_state.to_be_bytes());
    digest.update(generation.to_be_bytes());
    digest.update(authority_generation.to_be_bytes());
    let outcome: Option<&str> = row.try_get("outcome")?;
    match outcome {
        Some(present_outcome) => {
            digest.update([1]);
            hash_sealed_bytes(digest, present_outcome.as_bytes())?;
        }
        None => digest.update([0]),
    }
    Ok(())
}

fn hash_sealed_bytes(digest: &mut Sha256, bytes: &[u8]) -> Result<(), StoreError> {
    let length = u64::try_from(bytes.len())
        .map_err(|_| StoreError::Invalid("retained sweep outcome field exceeds bounds"))?;
    digest.update(length.to_be_bytes());
    digest.update(bytes);
    Ok(())
}

async fn persist_terminal_scope_outcomes(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO inventory.retained_sweep_scope_outcomes( \
            sweep_id,scope_key,root_scope_key,queue_state,generation,authority_generation,outcome) \
         SELECT w.sweep_id,w.scope_key, \
            CASE WHEN root.root_scope_key IS NOT NULL THEN root.root_scope_key \
                 WHEN expected.root_scope_key IS NOT NULL THEN expected.root_scope_key \
                 ELSE w.planned_root_scope_key END, \
            w.state,w.generation,w.authority_generation,o.outcome \
         FROM inventory.work_queue w \
         LEFT JOIN inventory.retained_sweep_roots root \
            ON root.sweep_id=w.sweep_id AND root.root_scope_key=w.scope_key \
         LEFT JOIN inventory.retained_sweep_roots expected \
            ON expected.sweep_id=w.sweep_id AND expected.root_scope_key=w.planned_root_scope_key \
         LEFT JOIN inventory.scope_outcomes o ON o.sweep_id=w.sweep_id AND o.scope_key=w.scope_key \
         WHERE w.sweep_id=$1 ON CONFLICT(sweep_id,scope_key) DO UPDATE SET \
            root_scope_key=EXCLUDED.root_scope_key,queue_state=EXCLUDED.queue_state, \
            generation=EXCLUDED.generation,authority_generation=EXCLUDED.authority_generation, \
            outcome=EXCLUDED.outcome",
    )
    .bind(sweep.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn persist_root_coverage(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    sqlx::query(
        "WITH coverage AS ( \
         SELECT r.sweep_id,r.root_scope_key, \
            coalesce(bool_or(o.scope_key=r.root_scope_key),false) AS queue_present, \
            count(o.scope_key)>0 AND bool_and(o.queue_state=2) AS terminal, \
            CASE WHEN count(o.scope_key)>0 AND bool_and(o.queue_state=2) \
                 THEN CASE WHEN bool_and(o.outcome IS NOT DISTINCT FROM 'complete' OR ( \
                     o.outcome='unobserved' AND actual_outcome.outcome='unobserved' \
                     AND actual_outcome.detail=$2 AND o.generation=0 \
                     AND o.authority_generation=0)) \
                     THEN 'complete' ELSE 'failed' END \
                 ELSE NULL END AS outcome \
         FROM inventory.retained_sweep_roots r \
         LEFT JOIN inventory.retained_sweep_scope_outcomes o \
            ON o.sweep_id=r.sweep_id AND o.root_scope_key=r.root_scope_key \
         LEFT JOIN inventory.scope_outcomes actual_outcome \
            ON actual_outcome.sweep_id=o.sweep_id AND actual_outcome.scope_key=o.scope_key \
         WHERE r.sweep_id=$1 GROUP BY r.sweep_id,r.root_scope_key) \
         UPDATE inventory.retained_sweep_roots r SET queue_present=c.queue_present, \
            terminal=c.terminal,outcome=c.outcome \
         FROM coverage c WHERE r.sweep_id=c.sweep_id AND r.root_scope_key=c.root_scope_key",
    )
    .bind(sweep.as_str())
    .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
