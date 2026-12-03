use crate::inventory::StoreError;
use sqlx::PgPool;

// Dedicated tag-endpoint coverage is tracked per resource so that, within one
// sweep, a complete dedicated read outranks the owner's inline tags regardless of
// commit order. Empty values mean no dedicated observation has been recorded.
const TAG_SOURCE_COLUMNS: &str = "ALTER TABLE inventory.tag_observations \
     ADD COLUMN IF NOT EXISTS dedicated_sweep text NOT NULL DEFAULT '', \
     ADD COLUMN IF NOT EXISTS dedicated_coverage text NOT NULL DEFAULT '' \
     CHECK(dedicated_coverage IN('','complete','partial','failed','unobserved'))";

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
     ON inventory.work_queue(sweep_id,last_complete,(md5(scope_key)::uuid),scope_key) WHERE state<>2";

// The previous binary's DDL-free open requires this index, so it stays through
// the rollback window. Removing it belongs in a later migration.
pub(super) const PENDING_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_scope \
     ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";

// Inspect the three additive migrations in one round trip on normal opens.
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
    EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=to_regclass('inventory.tag_observations') \
    AND a.attname='dedicated_coverage' AND NOT a.attisdropped) AS tag_source_ready, \
    to_regclass('inventory.work_queue_pending_dispersed') IS NOT NULL";

/// Schema-14 additive upgrades keep established installations compatible.
/// Kind tables only receive safe column removal for the unused, NULL-only JSONB.
/// Existing databases install these once; later opens only inspect the catalog.
pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let (legacy_ready, tag_source_ready, dispersed_ready): (bool, bool, bool) =
        sqlx::query_as(READY).fetch_one(pool).await?;
    if !legacy_ready {
        ensure_legacy(pool).await?;
    }
    if !tag_source_ready {
        ensure_tag_source(pool).await?;
    }
    if !dispersed_ready {
        ensure_dispersed(pool).await?;
    }
    Ok(())
}

async fn ensure_dispersed(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    let (_, _, dispersed_ready): (bool, bool, bool) =
        sqlx::query_as(READY).fetch_one(&mut *tx).await?;
    if !dispersed_ready {
        // Do not queue a ShareLock request behind a writer: later claims would
        // also wait behind this migration, even when touching different rows.
        sqlx::query("LOCK TABLE inventory.work_queue IN SHARE MODE NOWAIT")
            .execute(&mut *tx)
            .await?;
        sqlx::query(DISPERSED_INDEX).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn ensure_legacy(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    // Another opener may have finished the migration while this one waited.
    let (legacy_ready, _, _): (bool, bool, bool) =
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
