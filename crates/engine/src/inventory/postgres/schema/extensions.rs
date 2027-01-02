use crate::inventory::StoreError;
use futures_util::{TryStreamExt, stream};
use inventory_core::inventory::SqlName;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool, Row, postgres::PgRow};

const DISPERSED_INDEX_NAME: &str = "inventory.work_queue_pending_dispersed";
const DRAIN_INDEX_NAME: &str = "inventory.projection_drain_order";

const TAG_SOURCE_COLUMNS: &str = "ALTER TABLE inventory.tag_observations \
     ADD COLUMN IF NOT EXISTS dedicated_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS dedicated_coverage text NOT NULL DEFAULT '' \
     CHECK(dedicated_coverage IN('','complete','partial','failed','unobserved')), \
     ADD COLUMN IF NOT EXISTS dedicated_scope bytea, \
     ADD COLUMN IF NOT EXISTS observation_scope bytea, \
     ADD COLUMN IF NOT EXISTS observation_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS inline_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS selected_source text NOT NULL DEFAULT '' \
     CHECK(selected_source IN('','inline','dedicated')), \
     ADD COLUMN IF NOT EXISTS selected_observed_at bigint, \
     ADD COLUMN IF NOT EXISTS selected_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS payload_source text NOT NULL DEFAULT '' \
     CHECK(payload_source IN('','inline','dedicated')), \
     ADD COLUMN IF NOT EXISTS payload_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS dedicated_observed_at bigint CHECK(dedicated_observed_at>=0), \
     ADD COLUMN IF NOT EXISTS dedicated_last_complete_at bigint CHECK(dedicated_last_complete_at>=0)";
const MISS_AUTHORITY_COLUMNS: &str = "ALTER TABLE inventory.resource_scopes \
     ADD COLUMN IF NOT EXISTS work_scope_key bytea, \
     ADD COLUMN IF NOT EXISTS authority_fingerprint bytea CHECK(authority_fingerprint IS NULL OR octet_length(authority_fingerprint)=32), \
     ADD COLUMN IF NOT EXISTS planned_root_scope_key bytea; \
     ALTER TABLE inventory.scope_members \
     ADD COLUMN IF NOT EXISTS work_scope_key bytea, \
     ADD COLUMN IF NOT EXISTS authority_fingerprint bytea CHECK(authority_fingerprint IS NULL OR octet_length(authority_fingerprint)=32), \
     ADD COLUMN IF NOT EXISTS planned_root_scope_key bytea; \
     ALTER TABLE inventory.work_queue \
     ADD COLUMN IF NOT EXISTS admitted_by_scope bytea, \
     ADD COLUMN IF NOT EXISTS planned_root_scope_key bytea";

pub(super) const ACCOUNT_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_active_account \
     ON inventory.work_queue((substring(scope_key FROM 5 FOR 12)),sweep_id) \
     WHERE state IN(0,1)";

pub(super) const PENDING_ORDER_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_order \
     ON inventory.work_queue(sweep_id,last_complete,scope_key) WHERE state<>2";

pub(super) const DISPERSED_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_dispersed \
     ON inventory.work_queue(sweep_id,last_complete,early_start DESC,(md5(scope_key)::uuid),scope_key) WHERE state<>2";

pub(super) const PENDING_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_scope \
     ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";

pub(super) const RESOURCE_CURSOR_INDEX: &str = "CREATE INDEX resources_cursor_order \
     ON inventory.resources(account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\")";

pub(super) const EDGE_ENDPOINT_ORDER_INDEX: &str = "CREATE INDEX edges_to_ordered_endpoint \
     ON inventory.edges(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")";
pub(super) const UNRESOLVED_PENDING_INDEX: &str = "CREATE INDEX unresolved_refs_pending \
     ON inventory.unresolved_refs(resolution) WHERE resolution<>'resolved'";

pub(super) const OUTBOX_DRAIN_INDEX: &str = "CREATE INDEX projection_drain_order \
     ON inventory.projection_outbox(full_rebuild DESC,revision)";

const READY: &str = "SELECT \
    (to_regclass('inventory.work_queue_active_account') IS NOT NULL \
    AND to_regclass('inventory.fleet_accounts') IS NOT NULL \
    AND to_regclass('inventory.work_queue_pending_order') IS NOT NULL \
    AND to_regclass('inventory.work_queue_pending_scope') IS NOT NULL \
    AND to_regclass('inventory.tags_key_value') IS NOT NULL \
    AND to_regclass('inventory.edges_to_endpoint') IS NOT NULL \
    AND to_regclass('inventory.resource_parents_child') IS NOT NULL \
    AND to_regclass('inventory.resources_kind') IS NOT NULL \
    AND NOT EXISTS(SELECT 1 FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid \
    WHERE c.relnamespace='inventory'::regnamespace \
    AND c.relname IN(SELECT table_name FROM inventory.kinds) \
    AND a.attname='nested' AND NOT a.attisdropped)) AS legacy_ready, \
    (EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_coverage' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_sweep' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='inline_sweep' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='selected_source' AND NOT a.attisdropped) \
     AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
      AND a.attname='selected_observed_at' AND NOT a.attisdropped) \
     AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
      AND a.attname='selected_sweep' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='payload_source' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='payload_sweep' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_scope' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='observation_scope' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='observation_sweep' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_observed_at' AND NOT a.attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_last_complete_at' AND NOT a.attisdropped)) AS tag_source_ready, \
    (COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass('inventory.work_queue_pending_dispersed')),false) \
     AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
                AND attname='early_start' AND NOT attisdropped)) AS dispersed_ready, \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.resources_cursor_order')),false) AS cursor_ready, \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.edges_to_ordered_endpoint')),false) AS edge_order_ready, \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.projection_drain_order')),false) AS drain_ready, \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.unresolved_refs_pending')),false) AS unresolved_pending_ready, \
    NOT EXISTS(SELECT 1 FROM inventory.kind_schemas s WHERE NOT EXISTS( \
        SELECT 1 FROM pg_class c WHERE c.relnamespace='inventory'::regnamespace \
        AND c.relname=s.table_name::name AND c.relkind='r')) AS kinds_ready, \
    EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
    AND attname='authority_key' AND NOT attisdropped) AS authority_ready, \
    (EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.resource_scopes') \
    AND attname='work_scope_key' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.resource_scopes') \
     AND attname='authority_fingerprint' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.resource_scopes') \
     AND attname='planned_root_scope_key' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.scope_members') \
     AND attname='work_scope_key' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.scope_members') \
     AND attname='authority_fingerprint' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.scope_members') \
     AND attname='planned_root_scope_key' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
     AND attname='admitted_by_scope' AND NOT attisdropped) AND \
     EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
     AND attname='planned_root_scope_key' AND NOT attisdropped)) AS miss_authority_ready, \
    EXISTS(SELECT 1 FROM inventory.metadata WHERE key='projection_batch_accounting' \
           AND value=convert_to('1','UTF8')) AS batch_accounting_ready, \
    COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass('inventory.resource_scopes_observed_sweep')),false) AS observed_ready, \
    (SELECT count(*)=2 FROM pg_constraint WHERE conrelid='inventory.work_queue'::regclass AND contype='c' AND convalidated \
        AND conname IN('work_queue_admitted_by_scope_check','work_queue_planned_root_scope_key_check')) AS scope_bounds_ready";

pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let ready = sqlx::query(READY).fetch_one(pool).await?;
    if !ready.try_get::<bool, _>("kinds_ready")? {
        return Err(StoreError::Invalid("inventory kind table is missing"));
    }
    let drain_ready = ready.try_get::<bool, _>("drain_ready")?;
    if drain_ready && !ready.try_get::<bool, _>("batch_accounting_ready")? {
        let mut connection = pool.acquire().await?;
        reconcile_batch_accounting(&mut connection, false).await?;
    }
    if !ready.try_get::<bool, _>("legacy_ready")? {
        ensure_legacy(pool).await?;
    }
    if !columns_ready(&ready)? {
        ensure_columns(pool).await?;
    }
    if !ready.try_get::<bool, _>("dispersed_ready")? {
        ensure_dispersed(pool).await?;
    }
    ensure_indexes(pool, &ready).await
}

async fn ensure_indexes(pool: &PgPool, ready: &PgRow) -> Result<(), StoreError> {
    if !ready.try_get::<bool, _>("observed_ready")? {
        ensure_concurrent_index(pool,
            "inventory.resource_scopes_observed_sweep",
            "CREATE INDEX CONCURRENTLY resource_scopes_observed_sweep ON inventory.resource_scopes(observed_sweep)",
            "DROP INDEX CONCURRENTLY inventory.resource_scopes_observed_sweep",
        ).await?;
    }
    if !ready.try_get::<bool, _>("cursor_ready")? {
        ensure_concurrent_index(
            pool,
            "inventory.resources_cursor_order",
            "CREATE INDEX CONCURRENTLY resources_cursor_order ON inventory.resources(account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\")",
            "DROP INDEX CONCURRENTLY inventory.resources_cursor_order",
        )
        .await?;
    }
    if !ready.try_get::<bool, _>("edge_order_ready")? {
        ensure_concurrent_index(
            pool,
            "inventory.edges_to_ordered_endpoint",
            "CREATE INDEX CONCURRENTLY edges_to_ordered_endpoint ON inventory.edges(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")",
            "DROP INDEX CONCURRENTLY inventory.edges_to_ordered_endpoint",
        )
        .await?;
    }
    if !ready.try_get::<bool, _>("drain_ready")? {
        ensure_concurrent_index(
            pool,
            DRAIN_INDEX_NAME,
            "CREATE INDEX CONCURRENTLY projection_drain_order ON inventory.projection_outbox(full_rebuild DESC,revision)",
            "DROP INDEX CONCURRENTLY inventory.projection_drain_order",
        )
        .await?;
    }
    if !ready.try_get::<bool, _>("unresolved_pending_ready")? {
        ensure_concurrent_index(
            pool,
            "inventory.unresolved_refs_pending",
            "CREATE INDEX CONCURRENTLY unresolved_refs_pending ON inventory.unresolved_refs(resolution) WHERE resolution<>'resolved'",
            "DROP INDEX CONCURRENTLY inventory.unresolved_refs_pending",
        )
        .await?;
    }
    Ok(())
}

async fn ensure_concurrent_index(
    pool: &PgPool,
    index_name: &str,
    create_statement: &'static str,
    drop_statement: &'static str,
) -> Result<(), StoreError> {
    let mut connection = pool.acquire().await?;
    connection.close_on_drop();
    loop {
        let acquired: bool = sqlx::query_scalar(
            "SELECT pg_try_advisory_lock(hashtextextended('inventory.schema_index_init',0))",
        )
        .fetch_one(&mut *connection)
        .await?;
        if acquired {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    let ready_sql =
        "SELECT COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass($1)),false)";
    let result = async {
        let ready: bool = sqlx::query_scalar(ready_sql)
            .bind(index_name)
            .fetch_one(&mut *connection)
            .await?;
        if !ready {
            if index_name == DISPERSED_INDEX_NAME {
                sqlx::query("SET lock_timeout='1s'")
                    .execute(&mut *connection)
                    .await?;
            }
            if index_name == DRAIN_INDEX_NAME {
                reconcile_batch_accounting(&mut connection, true).await?;
            }
            let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
                .bind(index_name)
                .fetch_one(&mut *connection)
                .await?;
            if exists {
                sqlx::query(drop_statement)
                    .execute(&mut *connection)
                    .await?;
            }
            sqlx::query(create_statement)
                .execute(&mut *connection)
                .await?;
        }
        Ok::<(), StoreError>(())
    }
    .await;

    let unlock = sqlx::query_scalar::<_, bool>(
        "SELECT pg_advisory_unlock(hashtextextended('inventory.schema_index_init',0))",
    )
    .fetch_one(&mut *connection)
    .await;
    result?;
    if !unlock? {
        return Err(StoreError::Invalid("schema index advisory lock was lost"));
    }
    Ok(())
}

async fn ensure_dispersed(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let ready = sqlx::query(READY).fetch_one(&mut *tx).await?;
    if ready.try_get::<bool, _>("dispersed_ready")? {
        tx.commit().await?;
        return Ok(());
    }
    let has_priority: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid='inventory.work_queue'::regclass \
         AND attname='early_start' AND NOT attisdropped)",
    )
    .fetch_one(&mut *tx)
    .await?;
    if !has_priority {
        sqlx::query("SET LOCAL lock_timeout='1s'")
            .execute(&mut *tx)
            .await?;
        sqlx::query("ALTER TABLE inventory.work_queue ADD COLUMN early_start boolean NOT NULL DEFAULT false")
            .execute(&mut *tx).await?;
        sqlx::query("DROP INDEX IF EXISTS inventory.work_queue_pending_dispersed")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    ensure_concurrent_index(
        pool, DISPERSED_INDEX_NAME,
        "CREATE INDEX CONCURRENTLY work_queue_pending_dispersed ON inventory.work_queue(sweep_id,last_complete,early_start DESC,(md5(scope_key)::uuid),scope_key) WHERE state<>2",
        "DROP INDEX CONCURRENTLY inventory.work_queue_pending_dispersed",
    ).await
}

async fn ensure_legacy(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let ready = sqlx::query(READY).fetch_one(&mut *tx).await?;
    if ready.try_get::<bool, _>("legacy_ready")? {
        tx.commit().await?;
        return Ok(());
    }
    create_legacy_indexes(&mut tx).await?;
    let obsolete = obsolete_nested_tables(&mut tx).await?;
    sqlx::query(super::super::fleet::CREATE)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    stream::iter(obsolete.into_iter().map(Ok))
        .try_for_each(|name| remove_nested(pool, name))
        .await
}

async fn create_legacy_indexes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), StoreError> {
    for statement in [
        ACCOUNT_INDEX,
        PENDING_ORDER_INDEX,
        PENDING_INDEX,
        "CREATE INDEX IF NOT EXISTS tags_key_value ON inventory.tags(tag_key,tag_value)",
        "CREATE INDEX IF NOT EXISTS edges_to_endpoint ON inventory.edges(to_account,to_region,to_kind,to_id)",
        "CREATE INDEX IF NOT EXISTS resource_parents_child ON inventory.resource_parents(child_account,child_region,child_kind,child_id,scope_key)",
        "CREATE INDEX IF NOT EXISTS resources_kind ON inventory.resources(kind)",
    ] {
        sqlx::query(statement).execute(&mut **tx).await?;
    }
    Ok(())
}

async fn obsolete_nested_tables(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT k.table_name FROM inventory.kinds k
         JOIN pg_class c ON c.relname=k.table_name::name AND c.relnamespace='inventory'::regnamespace
         JOIN pg_attribute a ON a.attrelid=c.oid AND a.attname='nested' AND NOT a.attisdropped
         ORDER BY k.table_name",
    ).fetch_all(&mut **tx).await?)
}

async fn remove_nested(pool: &PgPool, name: String) -> Result<(), StoreError> {
    let table = SqlName::parse(&name)?;
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.kinds k
          JOIN pg_class c ON c.relname=k.table_name::name AND c.relnamespace='inventory'::regnamespace
          JOIN pg_attribute a ON a.attrelid=c.oid AND a.attname='nested' AND NOT a.attisdropped
          WHERE k.table_name=$1)",
    ).bind(table.as_str()).fetch_one(&mut *tx).await?;
    if exists {
        sqlx::query(AssertSqlSafe(format!(
            "ALTER TABLE inventory.\"{}\" DROP COLUMN nested",
            table.as_str()
        )))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

fn columns_ready(ready: &PgRow) -> Result<bool, StoreError> {
    Ok(ready.try_get::<bool, _>("authority_ready")?
        && ready.try_get::<bool, _>("miss_authority_ready")?
        && ready.try_get::<bool, _>("tag_source_ready")?
        && ready.try_get::<bool, _>("scope_bounds_ready")?)
}

const INSTALL_BOUNDS: &str = "DO $bounds$ BEGIN
    IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='inventory.work_queue'::regclass
                  AND conname='work_queue_admitted_by_scope_check') THEN
        ALTER TABLE inventory.work_queue ADD CONSTRAINT work_queue_admitted_by_scope_check
            CHECK(octet_length(admitted_by_scope)<=16384) NOT VALID;
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='inventory.work_queue'::regclass
                  AND conname='work_queue_planned_root_scope_key_check') THEN
        ALTER TABLE inventory.work_queue ADD CONSTRAINT work_queue_planned_root_scope_key_check
            CHECK(octet_length(planned_root_scope_key)<=16384) NOT VALID;
    END IF;
END $bounds$";

async fn ensure_columns(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let ready = sqlx::query(READY).fetch_one(&mut *tx).await?;
    install_missing_columns(&mut tx, &ready).await?;
    let add_bounds = !ready.try_get::<bool, _>("scope_bounds_ready")?;
    if add_bounds {
        sqlx::query(INSTALL_BOUNDS).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if add_bounds {
        validate_scope_bounds(pool).await?;
    }
    Ok(())
}

async fn install_missing_columns(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ready: &PgRow,
) -> Result<(), StoreError> {
    if !ready.try_get::<bool, _>("authority_ready")? {
        sqlx::query(
            "ALTER TABLE inventory.work_queue ADD COLUMN IF NOT EXISTS authority_key bytea",
        )
        .execute(&mut **tx)
        .await?;
    }
    if !ready.try_get::<bool, _>("miss_authority_ready")? {
        sqlx::raw_sql(MISS_AUTHORITY_COLUMNS)
            .execute(&mut **tx)
            .await?;
    }
    if !ready.try_get::<bool, _>("tag_source_ready")? {
        sqlx::query(TAG_SOURCE_COLUMNS).execute(&mut **tx).await?;
    }
    Ok(())
}

async fn validate_scope_bounds(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    sqlx::query(
        "ALTER TABLE inventory.work_queue
        VALIDATE CONSTRAINT work_queue_admitted_by_scope_check,
        VALIDATE CONSTRAINT work_queue_planned_root_scope_key_check",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn reconcile_batch_accounting(
    connection: &mut PgConnection,
    rebuilding_index: bool,
) -> Result<(), StoreError> {
    let mut tx = connection.begin().await?;
    super::super::outbox::lock_revision(&mut tx).await?;
    sqlx::query(
        "WITH upgraded AS (
            INSERT INTO inventory.metadata(key,value)
            VALUES('projection_batch_accounting',convert_to('1','UTF8'))
            ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
            WHERE $1 OR metadata.value IS DISTINCT FROM EXCLUDED.value
            RETURNING 1
         )
         INSERT INTO inventory.metadata(key,value)
         SELECT 'projection_outbox_pending_count',
                convert_to((SELECT count(*) FROM inventory.projection_outbox)::text,'UTF8')
         FROM upgraded
         ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
         WHERE metadata.value IS DISTINCT FROM EXCLUDED.value",
    )
    .bind(rebuilding_index)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
