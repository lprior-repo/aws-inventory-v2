use super::super::{PgStore, StoreError};
use super::{LastSweep, RunStart, decide_start, last_completed};
use inventory_core::inventory::AccountId;

/// Resolve resume-versus-new against the database's real state.
pub async fn plan_run(store: &PgStore, account: &AccountId) -> Result<RunStart, StoreError> {
    let Some(sweep) = store.discover_active_sweep_for(account).await? else {
        return Ok(decide_start(None, account));
    };
    let owner = store.sweep_manifest_account(&sweep).await?;
    Ok(decide_start(Some((sweep, owner.as_deref())), account))
}

/// The account's latest successful sweep. Only drained sweeps with every scope complete
/// are marked `completed`, so failed or partial sweeps never qualify. Ties on `ended_at`
/// resolve to the greatest sweep id so the answer is deterministic.
pub async fn last_completed_sweep(
    store: &PgStore,
    account: &str,
) -> Result<Option<LastSweep>, StoreError> {
    let row: Option<(String, i64)> = sqlx::query_as(
        "SELECT sweep_id,ended_at FROM inventory.sweeps WHERE account=$1 AND completed=1 ORDER BY ended_at DESC,sweep_id DESC LIMIT 1",
    )
    .bind(account)
    .fetch_optional(&store.pool)
    .await?;
    Ok(last_completed(row))
}
