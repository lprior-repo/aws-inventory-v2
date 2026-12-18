use crate::inventory::StoreError;
use sqlx::{Connection, PgConnection, PgPool};

const DRAIN_INDEX_NAME: &str = "inventory.projection_drain_order";

// Dedicated tag-endpoint coverage is tracked per resource so that, within one
// sweep, a complete dedicated read outranks the owner's inline tags regardless of
// commit order. Empty values mean no dedicated observation has been recorded.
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

// Claim eligibility includes both ready work and expired leases. Putting state
// before last_complete forces dense queues to sort all eligible work. This
// index also retains the sweep prefix used by pending-work checks.
pub(super) const PENDING_ORDER_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_order \
     ON inventory.work_queue(sweep_id,last_complete,scope_key) WHERE state<>2";

// Within one age cohort, disperse the region-prefixed keys across claims.
// The original key resolves hash collisions; the digest is never an identity.
pub(super) const DISPERSED_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_dispersed \
     ON inventory.work_queue(sweep_id,last_complete,early_start DESC,(md5(scope_key)::uuid),scope_key) WHERE state<>2";

// The previous binary's DDL-free open requires this index, so it stays through
// the rollback window. Removing it belongs in a later migration.
pub(super) const PENDING_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_scope \
     ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";

// Matches the C-collated resource keyset ordering. The primary key uses the
// database default collation and cannot satisfy this order on non-C databases.
pub(super) const RESOURCE_CURSOR_INDEX: &str = "CREATE INDEX resources_cursor_order \
     ON inventory.resources(account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\")";

// The target prefix narrows incoming edges to one endpoint. The remaining
// columns match the edge page's C-collated order; the complete key is the same
// ten endpoint/relation/source values as the edges primary key.
pub(super) const EDGE_ENDPOINT_ORDER_INDEX: &str = "CREATE INDEX edges_to_ordered_endpoint \
     ON inventory.edges(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")";
pub(super) const UNRESOLVED_PENDING_INDEX: &str = "CREATE INDEX unresolved_refs_pending \
     ON inventory.unresolved_refs(resolution) WHERE resolution<>'resolved'";

// Rebuilds first, then revision order. Keep the potentially wide key out
// of the index. PostgreSQL incrementally sorts ties by resource_key.
pub(super) const OUTBOX_DRAIN_INDEX: &str = "CREATE INDEX projection_drain_order \
     ON inventory.projection_outbox(full_rebuild DESC,revision)";

// Inspect additive migrations in one round trip on normal opens. A missing or
// invalid cursor index is not ready and is repaired with concurrent DDL below.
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
    (to_regclass('inventory.work_queue_pending_dispersed') IS NOT NULL \
     AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
                AND attname='early_start' AND NOT attisdropped)), \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.resources_cursor_order')),false), \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.edges_to_ordered_endpoint')),false), \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.projection_drain_order')),false), \
    COALESCE((SELECT indisvalid FROM pg_index \
    WHERE indexrelid=to_regclass('inventory.unresolved_refs_pending')),false), \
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
           AND value=convert_to('1','UTF8')) AS batch_accounting_ready";

/// Schema-14 additive upgrades keep established installations compatible.
/// Kind tables only receive safe column removal for the unused, NULL-only JSONB.
/// Existing databases install these once; later opens only inspect the catalog.
pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let (
        legacy_ready,
        tag_source_ready,
        dispersed_ready,
        cursor_ready,
        edge_order_ready,
        drain_ready,
        unresolved_pending_ready,
        kinds_ready,
        authority_ready,
        miss_authority_ready,
        batch_accounting_ready,
    ): (bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool) =
        sqlx::query_as(READY).fetch_one(pool).await?;
    // A definition without its physical table may represent lost inventory.
    // Never silently replace it with an empty table or publish this schema.
    if !kinds_ready {
        return Err(StoreError::Invalid("inventory kind table is missing"));
    }
    if drain_ready && !batch_accounting_ready {
        let mut connection = pool.acquire().await?;
        reconcile_batch_accounting(&mut connection, false).await?;
    }
    if !legacy_ready {
        ensure_legacy(pool).await?;
    }
    if !authority_ready {
        // No backfill or default. Old writers can still insert rows, which
        // the completion compatibility path recognizes by their NULL key.
        sqlx::query(
            "ALTER TABLE inventory.work_queue ADD COLUMN IF NOT EXISTS authority_key bytea",
        )
        .execute(pool)
        .await?;
    }
    if !miss_authority_ready {
        ensure_miss_authority(pool).await?;
    }
    if !tag_source_ready {
        ensure_tag_source(pool).await?;
    }
    if !dispersed_ready {
        ensure_dispersed(pool).await?;
    }
    if !cursor_ready {
        ensure_concurrent_index(
            pool,
            "inventory.resources_cursor_order",
            "CREATE INDEX CONCURRENTLY resources_cursor_order ON inventory.resources(account COLLATE \"C\",region COLLATE \"C\",kind COLLATE \"C\",id COLLATE \"C\")",
            "DROP INDEX CONCURRENTLY inventory.resources_cursor_order",
        )
        .await?;
    }
    if !edge_order_ready {
        ensure_concurrent_index(
            pool,
            "inventory.edges_to_ordered_endpoint",
            "CREATE INDEX CONCURRENTLY edges_to_ordered_endpoint ON inventory.edges(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")",
            "DROP INDEX CONCURRENTLY inventory.edges_to_ordered_endpoint",
        )
        .await?;
    }
    if !drain_ready {
        ensure_concurrent_index(
            pool,
            DRAIN_INDEX_NAME,
            "CREATE INDEX CONCURRENTLY projection_drain_order ON inventory.projection_outbox(full_rebuild DESC,revision)",
            "DROP INDEX CONCURRENTLY inventory.projection_drain_order",
        )
        .await?;
    }
    if !unresolved_pending_ready {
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

/// Build this potentially large index without blocking inventory writes.
/// Session-level serialization uses a dedicated advisory key, separate from
/// schema DDL, so old blocking schema-lock waiters cannot deadlock this CIC.
/// The dedicated connection is closed on drop so cancellation cannot return a
/// session holding the lock to the pool.
async fn ensure_concurrent_index(
    pool: &PgPool,
    index_name: &str,
    create_statement: &'static str,
    drop_statement: &'static str,
) -> Result<(), StoreError> {
    let mut connection = pool.acquire().await?;
    connection.close_on_drop();
    // Never queue a blocking advisory-lock query here. A waiter would hold an
    // open transaction snapshot while the owner runs CREATE INDEX CONCURRENTLY;
    // PostgreSQL then makes the owner wait for that very waiter to finish.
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
            // Recount under the same fence as writers, once per index repair.
            // Use the existing connection so a one-slot pool cannot deadlock.
            // Commit the repair before publishing a valid index.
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
        return Err(StoreError::Invalid("resource cursor index lock was lost"));
    }
    Ok(())
}

async fn ensure_dispersed(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let (_, _, dispersed_ready, _, _, _): (bool, bool, bool, bool, bool, bool) =
        sqlx::query_as(READY).fetch_one(&mut *tx).await?;
    if !dispersed_ready {
        // Replace the old ordering atomically. Never enqueue a blocking
        // lock behind an active sweep. Index-only repairs still allow readers.
        let has_priority: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid='inventory.work_queue'::regclass \
             AND attname='early_start' AND NOT attisdropped)",
        ).fetch_one(&mut *tx).await?;
        if has_priority {
            sqlx::query("LOCK TABLE inventory.work_queue IN SHARE MODE NOWAIT")
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("LOCK TABLE inventory.work_queue IN ACCESS EXCLUSIVE MODE NOWAIT")
                .execute(&mut *tx)
                .await?;
            sqlx::query("ALTER TABLE inventory.work_queue ADD COLUMN early_start boolean NOT NULL DEFAULT false")
                .execute(&mut *tx).await?;
            sqlx::query("DROP INDEX IF EXISTS inventory.work_queue_pending_dispersed")
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(DISPERSED_INDEX).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn ensure_legacy(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    // Another opener may have finished the migration while this one waited.
    let (legacy_ready, _, _, _, _, _): (bool, bool, bool, bool, bool, bool) =
        sqlx::query_as(READY).fetch_one(&mut *tx).await?;
    if legacy_ready {
        tx.commit().await?;
        return Ok(());
    }
    sqlx::query(ACCOUNT_INDEX).execute(&mut *tx).await?;
    sqlx::query(PENDING_ORDER_INDEX).execute(&mut *tx).await?;
    sqlx::query(PENDING_INDEX).execute(&mut *tx).await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS tags_key_value ON inventory.tags(tag_key,tag_value)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS edges_to_endpoint ON inventory.edges(to_account,to_region,to_kind,to_id)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS resource_parents_child ON inventory.resource_parents(child_account,child_region,child_kind,child_id,scope_key)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS resources_kind ON inventory.resources(kind)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DO $migration$ DECLARE table_name text; BEGIN FOR table_name IN SELECT k.table_name FROM inventory.kinds AS k LOOP EXECUTE format('ALTER TABLE inventory.%I DROP COLUMN IF EXISTS nested', table_name); END LOOP; END $migration$")
        .execute(&mut *tx)
        .await?;
    sqlx::query(super::super::fleet::CREATE)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

// Touches only inventory.tag_observations, so it never runs the kind-wide DDL.
// ADD COLUMN IF NOT EXISTS is idempotent, so concurrent openers converge.
async fn ensure_tag_source(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    sqlx::query(TAG_SOURCE_COLUMNS).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn ensure_miss_authority(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    sqlx::raw_sql(MISS_AUTHORITY_COLUMNS).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Before batch acknowledgements accounted for rows actually deleted, a
/// plausible ledger value could be inflated. Recount once under the writer
/// fence and record the upgrade marker in the same transaction.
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
