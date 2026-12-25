use super::*;
use crate::inventory::SweepPlan;
use inventory_core::inventory::{AccountId, OperationId, Region, ServiceId};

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

    pub async fn create_fleet_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &str,
        partition: crate::inventory::SweepPartition,
        regions: Option<&[String]>,
    ) -> Result<(), StoreError> {
        self.create_fleet_sweep_manifest_guarded(sweep, account, partition, regions, None)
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

    pub async fn create_fleet_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        regions: Option<&[String]>,
        plan: &SweepPlan,
    ) -> Result<(), StoreError> {
        self.create_fleet_sweep_manifest_with_plan_guarded(sweep, account, regions, plan, None)
            .await
    }

    pub(in crate::inventory::postgres) async fn create_sweep_manifest_with_plan_guarded(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &SweepPlan,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        self.publish_plan(sweep, account, None, plan, guard).await
    }

    pub(in crate::inventory::postgres) async fn create_fleet_sweep_manifest_with_plan_guarded(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        regions: Option<&[String]>,
        plan: &SweepPlan,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let partition = plan.selection().partition();
        // Empty means every enabled region; order does not change the selection.
        let mut regions = regions.map(<[String]>::to_vec).unwrap_or_default();
        regions.sort_unstable();
        regions.dedup();
        if regions.iter().any(|region| !partition.accepts_region(region)) {
            return Err(StoreError::Invalid("selected region partition mismatch"));
        }
        self.publish_plan(sweep, account, Some(&regions), plan, guard)
            .await
    }

    /// `regions` is the fleet request recorded on the sweep, if this is one.
    async fn publish_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        regions: Option<&[String]>,
        plan: &SweepPlan,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        if plan.selection().selected_accounts().first() != Some(account) {
            return Err(StoreError::Invalid("sweep plan account mismatch"));
        }
        if plan.catalog_digest() != self.registry.digest() {
            return Err(StoreError::Invalid("sweep plan catalog mismatch"));
        }
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, account).await?;
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, account).await?;
        let inserted = sqlx::query(
            "INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at,regions) \
             VALUES($1,$2,$3,$4,$5) ON CONFLICT(sweep_id) DO NOTHING",
        )
        .bind(sweep.as_str())
        .bind(account.as_str())
        .bind(plan.selection().partition().as_str())
        .bind(now()?)
        .bind(regions.unwrap_or_default())
        .execute(&mut *tx)
        .await?;
        let stored: Option<StoredSweepManifest> =
            sqlx::query_as(
                "SELECT s.partition,p.authority_fingerprint,p.plan_complete,p.planned_count,p.selection_mode \
                 FROM inventory.sweeps s LEFT JOIN inventory.sweep_plans p USING(sweep_id) \
             WHERE s.sweep_id=$1 AND s.account=$2",
        )
        .bind(sweep.as_str())
        .bind(account.as_str())
        .fetch_optional(&mut *tx)
        .await?;
        let Some((partition, fingerprint, complete, planned_count, mode)) = stored else {
            return Err(StoreError::AccountMismatch(account.clone(), None));
        };
        if partition != plan.selection().partition().as_str() {
            return Err(StoreError::Invalid("sweep partition mismatch"));
        }
        if let Some(regions) = regions
            && inserted.rows_affected() == 0
        {
            let same_selection: bool =
                sqlx::query_scalar("SELECT regions=$2 FROM inventory.sweeps WHERE sweep_id=$1")
                    .bind(sweep.as_str())
                    .bind(regions)
                    .fetch_one(&mut *tx)
                    .await?;
            if !same_selection {
                return Err(StoreError::Invalid(
                    "resume with the sweep's original region selection and partition",
                ));
            }
        }
        let expected_fingerprint = plan.authority_fingerprint();
        if let Some(fingerprint) = fingerprint {
            completion::validate_plan_start(&mut tx, sweep, account, plan).await?;
            if plan.planned_count() == 0 {
                sqlx::query(
                    "UPDATE inventory.sweeps SET completed=1,ended_at=GREATEST(ended_at,$2) WHERE sweep_id=$1 AND completed=0 \
                     AND NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1) \
                     AND NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$1)",
                )
                .bind(sweep.as_str())
                .bind(now()?)
                .execute(&mut *tx)
                .await?;
            }
            let expected_count = i64::try_from(plan.planned_count())
                .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
            if fingerprint.as_slice() != expected_fingerprint
                || complete != Some(true)
                || planned_count != Some(expected_count)
                || mode.as_deref() != Some(plan.selection().mode().as_str())
                || !persisted_plan_matches(&mut tx, sweep, plan).await?
            {
                return Err(StoreError::Invalid("sweep plan does not match"));
            }
            if plan.planned_count() == 0 {
                record_empty_plan_terminal(&mut tx, sweep).await?;
            }
        } else if inserted.rows_affected() == 1 {
            insert_plan(&mut tx, sweep, plan).await?;
            completion::record_plan_start(&mut tx, sweep, account, plan).await?;
            if plan.planned_count() == 0 {
                sqlx::query(
                    "UPDATE inventory.sweeps SET completed=1,ended_at=$2 WHERE sweep_id=$1 AND completed=0 \
                     AND NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1) \
                     AND NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes WHERE sweep_id=$1)",
                )
                .bind(sweep.as_str())
                .bind(now()?)
                .execute(&mut *tx)
                .await?;
                record_empty_plan_terminal(&mut tx, sweep).await?;
            }
        } else {
            return Err(StoreError::Invalid("legacy sweep has no persisted plan"));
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

    pub(in crate::inventory::postgres) async fn create_sweep_manifest_guarded(
        &self,
        sweep: &SweepId,
        account: &str,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let account = AccountId::parse(account)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, &account).await?;
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, &account).await?;
        let inserted = sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES($1,$2,$3) ON CONFLICT(sweep_id) DO NOTHING")
            .bind(sweep.as_str()).bind(account.as_str()).bind(now()?)
            .execute(&mut *tx).await?;
        if inserted.rows_affected() == 1 {
            completion::record_legacy_plan_start(&mut tx, sweep, &account).await?;
        } else {
            completion::validate_legacy_plan_start(&mut tx, sweep, &account).await?;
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

    pub(in crate::inventory::postgres) async fn create_fleet_sweep_manifest_guarded(
        &self,
        sweep: &SweepId,
        account: &str,
        partition: crate::inventory::SweepPartition,
        regions: Option<&[String]>,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let account = AccountId::parse(account)?;
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, &account).await?;
        let awaiting = accounts::awaiting_manifest(&mut tx, sweep, &account).await?;
        
        // Empty means every enabled region; order does not change the selection.
        let mut regions_array = regions.map(|r| r.to_vec()).unwrap_or_default();
        regions_array.sort_unstable();
        regions_array.dedup();
        let inserted = sqlx::query("INSERT INTO sweeps(sweep_id,account,partition,started_at,regions) VALUES($1,$2,$3,$4,$5) ON CONFLICT(sweep_id) DO NOTHING")
            .bind(sweep.as_str())
            .bind(account.as_str())
            .bind(partition.as_str())
            .bind(now()?)
            .bind(&regions_array)
            .execute(&mut *tx).await?;
        if inserted.rows_affected() == 1 {
            completion::record_legacy_plan_start(&mut tx, sweep, &account).await?;
        } else {
            completion::validate_legacy_plan_start(&mut tx, sweep, &account).await?;
            let same_selection: bool = sqlx::query_scalar(
                "SELECT partition=$2 AND regions=$3 FROM sweeps WHERE sweep_id=$1",
            )
            .bind(sweep.as_str())
            .bind(partition.as_str())
            .bind(&regions_array)
            .fetch_one(&mut *tx)
            .await?;
            if !same_selection {
                return Err(StoreError::Invalid(
                    "resume with the sweep's original region selection and partition",
                ));
            }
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
    let scopes: Vec<_> = plan.encoded_scopes().iter().map(Vec::as_slice).collect();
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
        let mut keys = Vec::new();
        keys.try_reserve_exact(batch.len())
            .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
        keys.extend(batch.iter().map(Vec::as_slice));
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
            crate::inventory::decode_scope_key(scope).map_or(true, |scope| !registry.allows(&scope))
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
    let Some((fingerprint, mode)) = persisted_plan_header(tx, sweep).await? else {
        return Ok(None);
    };
    if mode != "full" {
        return Ok(None);
    }
    let expected_catalog: Vec<u8> =
        sqlx::query_scalar("SELECT catalog_digest FROM inventory.sweep_plans WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(&mut **tx)
            .await?;
    let current_catalog: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='catalog_digest'")
            .fetch_optional(&mut **tx)
            .await?;
    if current_catalog.as_deref() != Some(expected_catalog.as_slice()) {
        return Ok(None);
    }
    Ok(Some(fingerprint))
}

pub async fn load_work_scope_lineage(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    work_scope: &[u8],
) -> Result<Option<([u8; 32], Vec<u8>)>, StoreError> {
    let Some(fingerprint) = load_full_sweep_plan_authority(tx, sweep).await? else {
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
    Ok(root_scope.map(|root| (fingerprint, root)))
}

struct PersistedPlan {
    fingerprint: [u8; 32],
    mode: String,
    selection: crate::inventory::SweepSelection,
    catalog_digest: [u8; 32],
    account: AccountId,
    planned_count: usize,
}

async fn persisted_plan_header(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
) -> Result<Option<([u8; 32], String)>, StoreError> {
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
    let expected =
        crate::inventory::sweep_plan_fingerprint(crate::inventory::SweepPlanFingerprintInput {
            selection: &plan.selection,
            catalog_digest: &plan.catalog_digest,
            encoded_scopes: &scopes,
        });
    if !matches!(expected, Ok(value) if value == plan.fingerprint) {
        return Ok(None);
    }
    Ok(Some((plan.fingerprint, plan.mode)))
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
    let count = usize::try_from(sqlx::Row::try_get::<i64, _>(&row, "planned_count")?).ok();
    if !complete
        || version != crate::inventory::SWEEP_PLAN_VERSION
        || count.is_none_or(|count| count > crate::inventory::MAX_SWEEP_PLAN_SCOPES)
        || fingerprint.len() != 32
        || digest.len() != 32
    {
        return Ok(None);
    }
    let (Some(selection_mode), Some(partition)) = (
        parse_selection_mode(&mode).ok(),
        parse_partition(&partition_text).ok(),
    ) else {
        return Ok(None);
    };
    let Some(arrays) = read_plan_dimensions(&row)? else {
        return Ok(None);
    };
    let Some((account, selection)) =
        decode_plan_dimensions(selection_mode, partition, &account_text, arrays)
    else {
        return Ok(None);
    };
    Ok(Some(PersistedPlan {
        fingerprint: fingerprint
            .try_into()
            .map_err(|_| StoreError::Invalid("invalid sweep plan fingerprint"))?,
        mode,
        selection,
        catalog_digest: digest
            .try_into()
            .map_err(|_| StoreError::Invalid("invalid sweep plan catalog digest"))?,
        account,
        planned_count: count.ok_or(StoreError::Invalid("invalid sweep plan count"))?,
    }))
}

fn strictly_increasing<T: Ord>(values: &[T]) -> bool {
    values
        .windows(2)
        .all(|pair| matches!(pair, [left, right] if left < right))
}

fn decode_plan_dimensions(
    mode: crate::inventory::SweepSelectionMode,
    partition: crate::inventory::SweepPartition,
    account_text: &str,
    arrays: RawPlanDimensions,
) -> Option<(AccountId, crate::inventory::SweepSelection)> {
    let account = parse_id(AccountId::parse, account_text).ok()?;
    let selected_accounts = parse_ids(arrays.0, AccountId::parse).ok()?;
    let selected_regions = parse_ids(arrays.1, Region::parse).ok()?;
    let selected_services = parse_ids(arrays.2, ServiceId::parse).ok()?;
    let selected_operations = parse_ids(arrays.3, OperationId::parse).ok()?;
    if selected_accounts.len() != 1
        || selected_accounts.first() != Some(&account)
        || !strictly_increasing(&selected_regions)
        || !strictly_increasing(&selected_services)
        || !strictly_increasing(&selected_operations)
    {
        return None;
    }
    let selection = crate::inventory::SweepSelection::from_canonical_dimensions(
        mode,
        partition,
        selected_accounts,
        selected_regions,
        selected_services,
        selected_operations,
    )
    .ok()?;
    Some((account, selection))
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
        _ => Ok(None),
    }
}

fn parse_selection_mode(value: &str) -> Result<crate::inventory::SweepSelectionMode, StoreError> {
    match value {
        "full" => Ok(crate::inventory::SweepSelectionMode::Full),
        "selected" => Ok(crate::inventory::SweepSelectionMode::Selected),
        _ => Err(StoreError::Invalid("invalid sweep plan mode")),
    }
}

fn parse_partition(value: &str) -> Result<crate::inventory::SweepPartition, StoreError> {
    match value {
        "aws" => Ok(crate::inventory::SweepPartition::Aws),
        "aws-cn" => Ok(crate::inventory::SweepPartition::AwsCn),
        "aws-us-gov" => Ok(crate::inventory::SweepPartition::AwsUsGov),
        _ => Err(StoreError::Invalid("invalid sweep partition")),
    }
}

fn parse_id<T>(
    parse: impl Fn(&str) -> Result<T, inventory_core::inventory::InventoryError>,
    value: &str,
) -> Result<T, StoreError> {
    parse(value).map_err(StoreError::from)
}

fn parse_ids<T>(
    values: Vec<String>,
    parse: impl Fn(&str) -> Result<T, inventory_core::inventory::InventoryError>,
) -> Result<Vec<T>, StoreError> {
    values.iter().map(|value| parse_id(&parse, value)).collect()
}

async fn read_plan_scope_keys(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &SweepId,
    plan: &PersistedPlan,
) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
    use futures_util::TryStreamExt;
    let limit = plan
        .planned_count
        .checked_add(1)
        .ok_or(StoreError::Invalid("sweep plan exceeds bounds"))?;
    let mut scopes = Vec::new();
    scopes
        .try_reserve_exact(plan.planned_count)
        .map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?;
    let mut stream = sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT scope_key FROM inventory.sweep_plan_scopes WHERE sweep_id=$1 ORDER BY scope_key LIMIT $2",
    )
    .bind(sweep.as_str())
    .bind(i64::try_from(limit).map_err(|_| StoreError::Invalid("sweep plan exceeds bounds"))?)
    .fetch(&mut **tx);
    let mut total = 0_usize;
    while let Some(key) = stream.try_next().await? {
        if scopes.len() >= plan.planned_count || key.len() > 16_384 {
            return Ok(None);
        }
        total = total
            .checked_add(key.len())
            .filter(|bytes| *bytes <= crate::inventory::MAX_SWEEP_PLAN_BYTES)
            .ok_or(StoreError::Invalid("sweep plan exceeds byte bound"))?;
        let Ok(decoded) = super::super::decode_scope_key(&key) else {
            return Ok(None);
        };
        if crate::inventory::work::transitions::encode_scope(&decoded)? != key
            || decoded.account() != &plan.account
            || matches!(decoded.region(), Region::Regional(region) if !plan.selection.partition().accepts_region(region.as_str()))
        {
            return Ok(None);
        }
        scopes.push(key);
    }
    if scopes.len() != plan.planned_count {
        return Ok(None);
    }
    Ok(Some(scopes))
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
        let ready = async |listener: &mut sqlx::postgres::PgListener| {
            sqlx::query_scalar::<_, i64>(
                "SELECT p.ordinality - 1 FROM UNNEST($1::text[], $2::text[]) \
                 WITH ORDINALITY AS p(sweep_id, account, ordinality) \
                 JOIN inventory.sweeps s USING(sweep_id, account) ORDER BY p.ordinality LIMIT 1",
            )
            .bind(&ids)
            .bind(&owners)
            .fetch_optional(listener)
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
            .map(|index| {
                usize::try_from(index)
                    .map_err(|_| StoreError::Invalid("invalid deferred profile index"))
            })
            .transpose()
    }
}
