use crate::inventory::StoreError;
use sqlx::PgPool;

pub(super) const ACCOUNT_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_active_account \
     ON inventory.work_queue((substring(scope_key FROM 5 FOR 12)),sweep_id) \
     WHERE state IN(0,1)";

pub(super) const PENDING_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_scope \
     ON inventory.work_queue(sweep_id,scope_key) WHERE state<>2";

/// Additive extensions preserve schema-14 resource storage and readers. Fleet
/// coordination itself requires every participating writer to use its wrapper.
/// Existing databases install these once; later opens only inspect the catalog.
pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT to_regclass('inventory.work_queue_active_account') IS NOT NULL \
         AND to_regclass('inventory.fleet_accounts') IS NOT NULL \
         AND to_regclass('inventory.work_queue_pending_scope') IS NOT NULL",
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
    sqlx::query(super::super::fleet::CREATE)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
