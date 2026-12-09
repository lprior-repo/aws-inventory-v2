use super::*;
use futures_util::TryStreamExt;
use inventory_core::inventory::AccountId;
use sqlx::Row;

impl PgStore {
    pub async fn resume_sweep(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        self.resume_sweep_guarded(sweep, account, None).await
    }

    pub(in crate::inventory::postgres) async fn resume_sweep_guarded(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        guard: Option<&fleet::FleetLease>,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        lease::lock(&mut tx).await?;
        fleet::validate(&mut tx, guard, account).await?;
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM work_queue WHERE sweep_id=$1 AND state IN(0,1))",
        )
        .bind(sweep.as_str())
        .fetch_one(&mut *tx)
        .await?;
        accounts::validate(&mut tx, sweep, account, active).await?;
        if active {
            accounts::active(&mut tx, account, Some(sweep)).await?;
            check_leases(&mut tx, sweep).await?;
            sqlx::query("UPDATE work_queue SET state=0,generation=generation+1,lease_until=0 WHERE sweep_id=$1 AND state=1")
                .bind(sweep.as_str()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn check_leases(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    // Lock every queue row across the validation and reset statements. Plain
    // claims do not take the fleet advisory lock, so locking only current
    // leases leaves a pending row claimable between these statements.
    let mut rows = sqlx::query("SELECT state,generation,lease_until>(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint AS live FROM work_queue WHERE sweep_id=$1 ORDER BY scope_key FOR UPDATE")
        .bind(sweep.as_str()).fetch(&mut **tx);
    let mut live = false;
    while let Some(row) = rows.try_next().await? {
        if row.try_get::<i64, _>("state")? != 1 {
            continue;
        }
        if row.try_get::<i64, _>("generation")? == i64::MAX {
            return Err(StoreError::LeaseGenerationOverflow);
        }
        live |= row.try_get::<bool, _>("live")?;
    }
    if live {
        return Err(StoreError::LiveLease);
    }
    Ok(())
}
