use crate::inventory::StoreError;
use sqlx::PgPool;

pub(super) const ACCOUNT_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_active_account \
     ON inventory.work_queue((substring(scope_key FROM 5 FOR 12)),sweep_id) \
     WHERE state IN(0,1)";

pub(super) const PENDING_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_scope \
     ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";
/// Schema-14 additive upgrades keep established installations compatible.
/// Kind tables only receive safe column removal for the unused, NULL-only JSONB.
pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT to_regclass('inventory.work_queue_active_account') IS NOT NULL \
         AND to_regclass('inventory.fleet_accounts') IS NOT NULL \
         AND to_regclass('inventory.work_queue_pending_scope') IS NOT NULL \
         AND to_regclass('inventory.tags_key_value') IS NOT NULL \
         AND to_regclass('inventory.edges_to_endpoint') IS NOT NULL \
         AND to_regclass('inventory.resource_parents_child') IS NOT NULL \
         AND to_regclass('inventory.resources_kind') IS NOT NULL \
         AND NOT EXISTS(SELECT 1 FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid \
         WHERE c.relnamespace='inventory'::regnamespace \
         AND c.relname IN(SELECT table_name FROM inventory.kinds) \
         AND a.attname='nested' AND NOT a.attisdropped)",
    )
    .fetch_one(pool)
    .await?;
    if exists {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    sqlx::query(ACCOUNT_INDEX).execute(&mut *tx).await?;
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
