use super::work::SweepId;
use super::{PgStore, StoreError};
use inventory_core::inventory::AccountId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunStart {
    Resume(SweepId),
    Fresh,
    Blocked(SweepId),
}

pub fn decide_start(active: Option<(SweepId, Option<&str>)>, account: &AccountId) -> RunStart {
    match active {
        None => RunStart::Fresh,
        Some((sweep, Some(owner))) if owner == account.as_str() => RunStart::Resume(sweep),
        Some((sweep, _)) => RunStart::Blocked(sweep),
    }
}

pub async fn plan_run(store: &PgStore, account: &AccountId) -> Result<RunStart, StoreError> {
    let Some(sweep) = store.discover_active_sweep_for(account).await? else {
        return Ok(RunStart::Fresh);
    };
    let owner = store.sweep_manifest_account(&sweep).await?;
    Ok(decide_start(Some((sweep, owner.as_deref())), account))
}

pub struct LastSweep {
    pub sweep_id: String,
    pub ended_at_ms: i64,
}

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
    Ok(row.map(|(sweep_id, ended_at_ms)| LastSweep {
        sweep_id,
        ended_at_ms,
    }))
}
