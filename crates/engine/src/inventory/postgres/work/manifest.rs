use super::{PgStore, StoreError, SweepId, accounts, completion, fleet, lease, now};
mod lineage;
use crate::inventory::SweepPlan;
use inventory_core::inventory::AccountId;
use lineage::{PersistedPlan, ScopeKeys};

#[cfg(test)]
mod tests;

type StoredSweepManifest = (
    String,
    Option<Vec<u8>>,
    Option<bool>,
    Option<i64>,
    Option<String>,
);

type RawPlanDimensions = (Vec<String>, Vec<String>, Vec<String>, Vec<String>);

struct StoredManifest {
    partition: String,
    fingerprint: Option<Vec<u8>>,
    complete: Option<bool>,
    planned_count: Option<i64>,
    mode: Option<String>,
    inserted: u64,
}

impl PgStore {
    /// Publish an immutable account identity for a sweep. Repeating the same
    /// identity is harmless; reusing a sweep id for another account is rejected.
    pub async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &str,
    ) -> Result<(), StoreError> {
        self.create_sweep_manifest_guarded(sweep, account, None)
            .await
    }

    pub async fn create_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &SweepPlan,
    ) -> Result<(), StoreError> {
        self.create_sweep_manifest_with_plan_guarded(sweep, account, plan, None)
            .await
    }

    pub(in crate::inventory::postgres) async fn create_sweep_manifest_with_plan_guarded(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &SweepPlan,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        self.validate_plan_identity(account, plan)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, account).await?;
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, account).await?;
        let inserted = insert_sweep(&mut tx, sweep, account, plan).await?;
        let stored = load_stored_manifest(&mut tx, sweep, account, inserted).await?;
        reconcile_stored_plan(&mut tx, sweep, account, plan, &stored).await?;
        if awaiting && inserted == 1 {
            notify_manifest(&mut tx, sweep).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    fn validate_plan_identity(
        &self,
        account: &AccountId,
        plan: &SweepPlan,
    ) -> Result<(), StoreError> {
        if plan.selection().selected_accounts().first() != Some(account) {
            return Err(StoreError::Invalid("sweep plan account mismatch"));
        }
        if plan.catalog_digest() != self.registry.digest() {
            return Err(StoreError::Invalid("sweep plan catalog mismatch"));
        }
        Ok(())
    }

    pub(in crate::inventory::postgres) async fn create_sweep_manifest_guarded(
        &self,
        sweep: &SweepId,
        account: &str,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let parsed_account = AccountId::parse(account)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, &parsed_account).await?;
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, &parsed_account).await?;
        let inserted = sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES($1,$2,$3) ON CONFLICT(sweep_id) DO NOTHING")
            .bind(sweep.as_str()).bind(parsed_account.as_str()).bind(now()?)
            .execute(&mut *tx).await?;
        if inserted.rows_affected() == 1 {
            completion::record_legacy_plan_start(&mut tx, sweep, &parsed_account).await?;
        } else {
            completion::validate_legacy_plan_start(&mut tx, sweep, &parsed_account).await?;
        }
        if awaiting && inserted.rows_affected() == 1 {
            sqlx::query("SELECT pg_notify($1, '')")
                .bind(channel(sweep)?)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn sweep_manifest_account(
        &self,
        sweep: &SweepId,
    ) -> Result<Option<String>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT account FROM sweeps WHERE sweep_id=$1")
                .bind(sweep.as_str())
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Compatibility discovery for callers expecting one database-wide sweep.
    /// Returns `MultipleActiveSweeps` when independent accounts are collecting.
    /// Account-aware callers should use [`Self::discover_active_sweep_for`].
    pub async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let active = lease::active(&mut tx, None).await?;
        tx.commit().await?;
        Ok(active)
    }

    /// Discover this account's unfinished traversal, including legacy queued
    /// work without a manifest. Resume still requires a matching manifest.
    pub async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let active = accounts::active(&mut tx, account, None).await?;
        tx.commit().await?;
        Ok(active)
    }
}

async fn insert_sweep(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
) -> Result<u64, StoreError> {
    Ok(sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at) \
         VALUES($1,$2,$3,$4) ON CONFLICT(sweep_id) DO NOTHING",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .bind(plan.selection().partition().as_str())
    .bind(now()?)
    .execute(&mut **tx)
    .await?
    .rows_affected())
}

async fn load_stored_manifest(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    inserted: u64,
) -> Result<StoredManifest, StoreError> {
    let stored: Option<StoredSweepManifest> = sqlx::query_as(
        "SELECT s.partition,p.authority_fingerprint,p.plan_complete,p.planned_count,p.selection_mode \
         FROM inventory.sweeps s LEFT JOIN inventory.sweep_plans p USING(sweep_id) \
     WHERE s.sweep_id=$1 AND s.account=$2",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    stored
        .map(
            |(partition, fingerprint, complete, planned_count, mode)| StoredManifest {
                partition,
                fingerprint,
                complete,
                planned_count,
                mode,
                inserted,
            },
        )
        .ok_or_else(|| StoreError::AccountMismatch(account.clone(), None))
}

async fn reconcile_stored_plan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
    stored: &StoredManifest,
) -> Result<(), StoreError> {
    if stored.partition != plan.selection().partition().as_str() {
        return Err(StoreError::Invalid("sweep partition mismatch"));
    }
    if stored.fingerprint.is_some() {
        validate_existing_plan(tx, sweep, account, plan, stored).await
    } else if stored.inserted == 1 {
        publish_new_plan(tx, sweep, account, plan).await
    } else {
        Err(StoreError::Invalid("legacy sweep has no persisted plan"))
    }
}

async fn validate_existing_plan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
    stored: &StoredManifest,
) -> Result<(), StoreError> {
    let present_fingerprint = stored
        .fingerprint
        .as_deref()
        .ok_or_else(|| StoreError::Invalid("legacy sweep has no persisted plan"))?;
    completion::validate_plan_start(tx, sweep, account, plan).await?;
    if plan.planned_count() == 0 {
        complete_empty_existing_sweep(tx, sweep).await?;
    }
    let expected_count = i64::try_from(plan.planned_count())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    if present_fingerprint != plan.authority_fingerprint()
        || stored.complete != Some(true)
        || stored.planned_count != Some(expected_count)
        || stored.mode.as_deref() != Some(plan.selection().mode().as_str())
        || !persisted_plan_matches(tx, sweep, plan).await?
    {
        return Err(StoreError::Invalid("sweep plan does not match"));
    }
    if plan.planned_count() == 0 {
        record_empty_plan_terminal(tx, sweep).await?;
    }
    Ok(())
}

async fn complete_empty_existing_sweep(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE inventory.sweeps SET completed=1,ended_at=GREATEST(ended_at,$2) WHERE sweep_id=$1 AND completed=0 \
         AND NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1) \
         AND NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$1)",
    )
    .bind(sweep.as_str())
    .bind(now()?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn publish_new_plan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
) -> Result<(), StoreError> {
    insert_plan(tx, sweep, plan).await?;
    completion::record_plan_start(tx, sweep, account, plan).await?;
    if plan.planned_count() == 0 {
        complete_empty_new_sweep(tx, sweep).await?;
        record_empty_plan_terminal(tx, sweep).await?;
    }
    Ok(())
}

async fn complete_empty_new_sweep(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE inventory.sweeps SET completed=1,ended_at=$2 WHERE sweep_id=$1 AND completed=0 \
         AND NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1) \
         AND NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$1)",
    )
    .bind(sweep.as_str())
    .bind(now()?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn notify_manifest(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_notify($1, '')")
        .bind(channel(sweep)?)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn record_empty_plan_terminal(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    let complete: bool = sqlx::query_scalar(
        "SELECT completed=1 \
         AND NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1) \
         AND NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$1) \
         FROM inventory.sweeps WHERE sweep_id=$1",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if complete {
        completion::record_terminal(tx, sweep, now()?).await?;
    }
    Ok(())
}

async fn persisted_plan_matches(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    plan: &SweepPlan,
) -> Result<bool, StoreError> {
    let count = i64::try_from(plan.planned_count())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    let scopes = lineage::scope_parameters(plan.encoded_scopes())?;
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM inventory.sweep_plans p \
         WHERE p.sweep_id=$1 AND p.plan_version=$4 \
           AND p.catalog_digest=$2 AND p.selected_accounts=$5::text[] \
           AND p.selected_regions=$6::text[] AND p.selected_services=$7::text[] \
           AND p.selected_operations=$8::text[] AND p.planned_count=$3 \
           AND p.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1) \
           AND NOT EXISTS(SELECT scope_key FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1 \
                          EXCEPT SELECT unnest($9::bytea[])) \
           AND NOT EXISTS(SELECT unnest($9::bytea[]) \
                          EXCEPT SELECT scope_key FROM inventory.sweep_plan_scopes s WHERE s.sweep_id=$1))",
    )
    .bind(sweep.as_str())
    .bind(plan.catalog_digest().as_slice())
    .bind(count)
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(plan.selected_accounts())
    .bind(plan.selected_regions())
    .bind(plan.selected_services())
    .bind(plan.selected_operations())
    .bind(scopes)
    .fetch_one(&mut **tx)
    .await?)
}

async fn insert_plan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    plan: &SweepPlan,
) -> Result<(), StoreError> {
    let count = i64::try_from(plan.planned_count())
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    let selection = plan.selection();
    sqlx::query(
        "INSERT INTO inventory.sweep_plans( \
            sweep_id,plan_version,selection_mode,catalog_digest,authority_fingerprint, \
            plan_complete,planned_count,selected_accounts,selected_regions, \
            selected_services,selected_operations) \
         VALUES($1,$2,$3,$4,$5,TRUE,$6,$7,$8,$9,$10)",
    )
    .bind(sweep.as_str())
    .bind(crate::inventory::SWEEP_PLAN_VERSION)
    .bind(selection.mode().as_str())
    .bind(plan.catalog_digest().as_slice())
    .bind(plan.authority_fingerprint().as_slice())
    .bind(count)
    .bind(plan.selected_accounts())
    .bind(plan.selected_regions())
    .bind(plan.selected_services())
    .bind(plan.selected_operations())
    .execute(&mut **tx)
    .await?;
    insert_plan_scopes(tx, sweep, plan.encoded_scopes()).await
}

async fn insert_plan_scopes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    scopes: &[Vec<u8>],
) -> Result<(), StoreError> {
    const BATCH_SIZE: usize = 1_000;
    for batch in scopes.chunks(BATCH_SIZE) {
        let keys = lineage::scope_parameters(batch)?;
        sqlx::query(
            "INSERT INTO inventory.sweep_plan_scopes(sweep_id,scope_key) \
             SELECT $1,scope_key FROM UNNEST($2::bytea[]) AS scope_key",
        )
        .bind(sweep.as_str())
        .bind(keys)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[cfg(feature = "memory-shadow")]
pub(in crate::inventory::postgres) async fn record_memory_plan(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    plan: &SweepPlan,
    registry: &crate::inventory::SchemaRegistry,
) -> Result<(), StoreError> {
    if plan.selection().selected_accounts().first() != Some(account)
        || plan.catalog_digest() != registry.digest()
        || plan.encoded_scopes().iter().any(|scope| {
            crate::inventory::decode_scope_key(scope)
                .map_or(true, |item_scope| !registry.allows(&item_scope))
        })
    {
        return Err(StoreError::Invalid(
            "memory shadow sweep plan does not match",
        ));
    }
    let partition: Option<String> = sqlx::query_scalar(
        "SELECT partition FROM inventory.sweeps WHERE sweep_id=$1 AND account=$2 FOR UPDATE",
    )
    .bind(sweep.as_str())
    .bind(account.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    if partition.as_deref() != Some(plan.selection().partition().as_str()) {
        return Err(StoreError::Invalid(
            "memory shadow sweep partition does not match",
        ));
    }
    insert_plan(tx, sweep, plan).await?;
    crate::inventory::postgres::completion::record_plan_start(tx, sweep, account, plan).await
}

pub(in crate::inventory::postgres) async fn load_full_sweep_plan_authority(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<Option<[u8; 32]>, StoreError> {
    let Some(fingerprint) = persisted_plan_header(tx, sweep).await? else {
        return Ok(None);
    };
    let expected_catalog: Vec<u8> =
        sqlx::query_scalar("SELECT catalog_digest FROM inventory.sweep_plans WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(&mut **tx)
            .await?;
    let current_catalog: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='catalog_digest'")
            .fetch_optional(&mut **tx)
            .await?;
    Ok(lineage::catalog_authority(
        &fingerprint,
        &expected_catalog,
        current_catalog.as_deref(),
    ))
}

pub async fn load_work_scope_lineage(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    work_scope: &[u8],
) -> Result<Option<([u8; 32], Vec<u8>)>, StoreError> {
    let authority = load_full_sweep_plan_authority(tx, sweep).await?;
    load_work_scope_lineage_with_authority(tx, sweep, work_scope, authority).await
}

pub async fn load_work_scope_lineage_with_authority(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    work_scope: &[u8],
    authority: Option<[u8; 32]>,
) -> Result<Option<([u8; 32], Vec<u8>)>, StoreError> {
    let Some(fingerprint) = authority else {
        return Ok(None);
    };
    let root_scope = sqlx::query_scalar::<_, Option<Vec<u8>>>(
        "WITH RECURSIVE lineage(scope_key,planned_root_scope_key,admitted_by_scope) AS ( \
             SELECT work.scope_key,work.planned_root_scope_key,work.admitted_by_scope \
             FROM inventory.work_queue work \
             WHERE work.sweep_id=$1 AND work.scope_key=$2 \
               AND work.planned_root_scope_key IS NOT NULL \
             UNION \
             SELECT parent.scope_key,parent.planned_root_scope_key,parent.admitted_by_scope \
             FROM lineage child \
             JOIN inventory.work_queue parent \
               ON parent.sweep_id=$1 AND parent.scope_key=child.admitted_by_scope \
             WHERE child.admitted_by_scope IS NOT NULL \
               AND parent.planned_root_scope_key=child.planned_root_scope_key) \
         SELECT (SELECT root.scope_key FROM lineage \
         JOIN inventory.sweep_plan_scopes root \
           ON root.sweep_id=$1 AND root.scope_key=lineage.scope_key \
         WHERE lineage.scope_key=lineage.planned_root_scope_key \
           AND lineage.admitted_by_scope IS NULL LIMIT 1)",
    )
    .bind(sweep.as_str())
    .bind(work_scope)
    .fetch_one(&mut **tx)
    .await?;
    Ok(lineage::root(&fingerprint, root_scope.as_deref()))
}

pub async fn load_work_scope_lineages(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    work_scopes: &[Vec<u8>],
) -> Result<Vec<Option<([u8; 32], Vec<u8>)>>, StoreError> {
    let authority = load_full_sweep_plan_authority(tx, sweep).await?;
    let mut lineages = Vec::new();
    for scope in work_scopes {
        lineages.push(load_work_scope_lineage_with_authority(tx, sweep, scope, authority).await?);
    }
    Ok(lineages)
}

async fn persisted_plan_header(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<Option<[u8; 32]>, StoreError> {
    let Some(row) = sqlx::query(PLAN_HEADER_SQL)
        .bind(sweep.as_str())
        .fetch_optional(&mut **tx)
        .await?
    else {
        return Ok(None);
    };
    let Some(plan) = decode_plan_header(row)? else {
        return Ok(None);
    };
    let Some(scopes) = read_plan_scope_keys(tx, sweep, &plan).await? else {
        return Ok(None);
    };
    Ok(plan.authority(&scopes))
}

fn decode_plan_header(row: sqlx::postgres::PgRow) -> Result<Option<PersistedPlan>, StoreError> {
    let (Some(fingerprint), Some(mode), Some(digest), Some(partition_text), Some(account_text)) = (
        sqlx::Row::try_get::<Option<Vec<u8>>, _>(&row, "authority_fingerprint")?,
        sqlx::Row::try_get::<Option<String>, _>(&row, "selection_mode")?,
        sqlx::Row::try_get::<Option<Vec<u8>>, _>(&row, "catalog_digest")?,
        sqlx::Row::try_get::<Option<String>, _>(&row, "partition")?,
        sqlx::Row::try_get::<Option<String>, _>(&row, "account")?,
    ) else {
        return Ok(None);
    };
    let version: i16 = sqlx::Row::try_get(&row, "plan_version")?;
    let complete: bool = sqlx::Row::try_get(&row, "plan_complete")?;
    let planned_count = sqlx::Row::try_get(&row, "planned_count")?;
    let header = lineage::Header {
        fingerprint,
        mode,
        digest,
        partition_text,
        account_text,
        version,
        complete,
        planned_count,
    };
    let Some(plan) = header.validate() else {
        return Ok(None);
    };
    Ok(read_plan_dimensions(&row)?.and_then(|arrays| plan.with_dimensions(arrays)))
}

fn read_plan_dimensions(
    row: &sqlx::postgres::PgRow,
) -> Result<Option<RawPlanDimensions>, StoreError> {
    let dimensions = (
        sqlx::Row::try_get::<Option<Vec<String>>, _>(row, "selected_accounts")?,
        sqlx::Row::try_get::<Option<Vec<String>>, _>(row, "selected_regions")?,
        sqlx::Row::try_get::<Option<Vec<String>>, _>(row, "selected_services")?,
        sqlx::Row::try_get::<Option<Vec<String>>, _>(row, "selected_operations")?,
    );
    match dimensions {
        (Some(accounts), Some(regions), Some(services), Some(operations)) => {
            Ok(Some((accounts, regions, services, operations)))
        }
        (Some(_), Some(_), Some(_), None) => Ok(None),
        (Some(_), Some(_), None, _) => Ok(None),
        (Some(_), None, _, _) => Ok(None),
        (None, _, _, _) => Ok(None),
    }
}

async fn read_plan_scope_keys(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    plan: &PersistedPlan,
) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
    use futures_util::TryStreamExt;
    let mut scopes = ScopeKeys::new(plan)?;
    let mut stream = sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 ORDER BY scope_key LIMIT $2",
    )
    .bind(sweep.as_str())
    .bind(scopes.limit()?)
    .fetch(&mut **tx);
    while let Some(key) = stream.try_next().await? {
        if !scopes.push(key)? {
            return Ok(None);
        }
    }
    Ok(scopes.finish())
}

const PLAN_HEADER_SQL: &str = "SELECT \
    CASE WHEN octet_length(authority_fingerprint)=32 THEN authority_fingerprint END AS authority_fingerprint, \
    CASE WHEN octet_length(selection_mode)<=16 THEN selection_mode END AS selection_mode, \
    plan_version,plan_complete,planned_count, \
    CASE WHEN octet_length(catalog_digest)=32 THEN catalog_digest END AS catalog_digest, \
    CASE WHEN octet_length(partition)<=10 THEN partition END AS partition, \
    CASE WHEN octet_length(account)=12 THEN account END AS account, \
    CASE WHEN cardinality(selected_accounts)=1 AND NOT EXISTS(SELECT 1 FROM unnest(selected_accounts) AS item(value) WHERE value IS NULL OR octet_length(value)<>12) THEN selected_accounts END AS selected_accounts, \
    CASE WHEN cardinality(selected_regions)<=128 AND NOT EXISTS(SELECT 1 FROM unnest(selected_regions) AS item(value) WHERE value IS NULL OR octet_length(value)>64) AND (SELECT COALESCE(sum(octet_length(value)::bigint),0) FROM unnest(selected_regions) AS item(value))<=10000 THEN selected_regions END AS selected_regions, \
    CASE WHEN cardinality(selected_services)<=256 AND NOT EXISTS(SELECT 1 FROM unnest(selected_services) AS item(value) WHERE value IS NULL OR octet_length(value)>128) AND (SELECT COALESCE(sum(octet_length(value)::bigint),0) FROM unnest(selected_services) AS item(value))<=34000 THEN selected_services END AS selected_services, \
    CASE WHEN cardinality(selected_operations)<=4096 AND NOT EXISTS(SELECT 1 FROM unnest(selected_operations) AS item(value) WHERE value IS NULL OR octet_length(value)>256) AND (SELECT COALESCE(sum(octet_length(value)::bigint),0) FROM unnest(selected_operations) AS item(value))<=1100000 THEN selected_operations END AS selected_operations \
    FROM inventory.sweep_plans JOIN inventory.sweeps USING(sweep_id) WHERE inventory.sweep_plans.sweep_id=$1";

// A channel is a hint only. Never copy identifiers into a notification or
// accept a notification as proof of ownership.
fn channel(sweep: &SweepId) -> Result<String, StoreError> {
    use sha2::{Digest, Sha224};
    base16ct::lower::encode_str(&Sha224::digest(sweep.as_str()), &mut [0; 56])
        .map(|hex| format!("inv_{hex}"))
        .map_err(|_| StoreError::Invalid("manifest channel encoding failed"))
}

impl PgStore {
    /// Wait for a deferred manifest. LISTEN before the snapshot closes the
    /// subscription race. Call once per idle cadence and race the wait with
    /// shutdown and the cadence timer. A single-slot pool only checks the
    /// snapshot, so manifest publication cannot be blocked by its own listener.
    pub async fn wait_for_manifest(
        &self,
        deferred: &[(SweepId, AccountId)],
    ) -> Result<Option<usize>, StoreError> {
        if deferred.is_empty() || deferred.len() > crate::cadence::MAX_PROFILES {
            return Err(StoreError::Invalid("invalid deferred profile count"));
        }
        let mut listener = sqlx::postgres::PgListener::connect_with(&self.pool).await?;
        let channels = deferred
            .iter()
            .map(|(sweep, _)| channel(sweep))
            .collect::<Result<Vec<_>, _>>()?;
        listener
            .listen_all(channels.iter().map(String::as_str))
            .await?;
        let ids: Vec<_> = deferred.iter().map(|(sweep, _)| sweep.as_str()).collect();
        let owners: Vec<_> = deferred.iter().map(|(_, owner)| owner.as_str()).collect();
        let ready = async |next_listener: &mut sqlx::postgres::PgListener| {
            sqlx::query_scalar::<_, i64>(
                "SELECT p.ordinality - 1 FROM UNNEST($1::text[], $2::text[]) \
                 WITH ORDINALITY AS p(sweep_id, account, ordinality) \
                 JOIN inventory.sweeps s USING(sweep_id, account) ORDER BY p.ordinality LIMIT 1",
            )
            .bind(&ids)
            .bind(&owners)
            .fetch_optional(next_listener)
            .await
        };
        let mut index = ready(&mut listener).await?;
        if index.is_none() && self.config.max_connections() > 1 {
            // Also recheck after a lost connection. No polling or unbounded
            // replay on spurious notifications; the regular timer is fallback.
            let _notification = listener.try_recv().await?;
            index = ready(&mut listener).await?;
        }
        index
            .map(|item_index| {
                usize::try_from(item_index)
                    .map_err(|_| StoreError::Invalid("invalid deferred profile index"))
            })
            .transpose()
    }
}
