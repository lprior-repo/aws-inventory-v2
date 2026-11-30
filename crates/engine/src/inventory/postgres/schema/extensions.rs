use crate::inventory::StoreError;
use sqlx::PgPool;

pub(super) const ACCOUNT_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_active_account \
     ON inventory.work_queue((substring(scope_key FROM 5 FOR 12)),sweep_id) \
     WHERE state IN(0,1)";

// Claim eligibility includes both ready work and expired leases. Putting state
// before last_complete forces dense queues to sort all eligible work. This
// index also retains the sweep prefix used by pending-work checks.
pub(super) const PENDING_ORDER_INDEX: &str = "CREATE INDEX IF NOT EXISTS work_queue_pending_order \
     ON inventory.work_queue(sweep_id,last_complete,scope_key) WHERE state<>2";

const READY: &str = "SELECT to_regclass('inventory.work_queue_active_account') IS NOT NULL \
    AND to_regclass('inventory.fleet_accounts') IS NOT NULL \
    AND to_regclass('inventory.work_queue_pending_order') IS NOT NULL \
    AND to_regclass('inventory.work_queue_pending_scope') IS NULL";

/// Extensions preserve schema-14 resource storage and readers. Fleet
/// coordination itself requires every participating writer to use its wrapper.
/// Existing databases install these once; later opens only inspect the catalog.
pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    let exists: bool = sqlx::query_scalar(READY).fetch_one(pool).await?;
    if exists {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    super::kinds::lock(&mut tx).await?;
    // Another opener may have finished the migration while this one waited.
    let exists: bool = sqlx::query_scalar(READY).fetch_one(&mut *tx).await?;
    if exists {
        tx.commit().await?;
        return Ok(());
    }
    let legacy: bool =
        sqlx::query_scalar("SELECT to_regclass('inventory.work_queue_pending_scope') IS NOT NULL")
            .fetch_one(&mut *tx)
            .await?;
    if legacy {
        // DROP INDEX needs this lock too. Acquire it before CREATE INDEX's
        // weaker lock to avoid a lock-upgrade deadlock with a reader that
        // subsequently writes. Only the one-time legacy replacement pauses
        // queue reads and writes; normal opens take neither schema/table lock.
        sqlx::query("LOCK TABLE inventory.work_queue IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(ACCOUNT_INDEX).execute(&mut *tx).await?;
    sqlx::query(PENDING_ORDER_INDEX).execute(&mut *tx).await?;
    // Replace the old sweep-prefix index atomically instead of maintaining a
    // second pending-work index on every queue write. The primary key retains
    // exact (sweep_id,scope_key) lookups.
    sqlx::query("DROP INDEX IF EXISTS inventory.work_queue_pending_scope")
        .execute(&mut *tx)
        .await?;
    sqlx::query(super::super::fleet::CREATE)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
