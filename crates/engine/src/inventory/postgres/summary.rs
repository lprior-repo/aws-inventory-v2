use super::PgStore;
use crate::inventory::{
    StoreError, SweepId, SweepSummary, WorkLease, WorkSpec, work::transitions::encode_scope,
};
use sqlx::{Row, postgres::PgRow};

// An explicit endpoint exclusion isn't a failed observation. Retain its
// non-authoritative outcome for coverage inspection, not for run completion.
const SUMMARY: &str = "SELECT count(*) FILTER(WHERE outcome='complete') AS complete_scopes,count(*) FILTER(WHERE outcome='partial') AS partial_scopes,count(*) FILTER(WHERE outcome='inaccessible') AS inaccessible_scopes,count(*) FILTER(WHERE outcome='unsupported') AS unsupported_scopes,count(*) FILTER(WHERE outcome='failed') AS failed_scopes,count(*) FILTER(WHERE outcome='unobserved' AND detail IS DISTINCT FROM $2) AS unobserved_scopes,(SELECT count(*) FROM (SELECT account,region,kind,id FROM resource_scopes WHERE observed_sweep=$1 GROUP BY account,region,kind,id) r) AS resources_observed,(SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND state IN(0,1)) AS work_pending FROM scope_outcomes WHERE sweep_id=$1";

impl PgStore {
    pub async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        let row = sqlx::query(SUMMARY)
            .bind(sweep.as_str())
            .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
            .fetch_one(&self.pool)
            .await?;
        Ok(SweepSummary {
            complete_scopes: count(&row, "complete_scopes")?,
            partial_scopes: count(&row, "partial_scopes")?,
            inaccessible_scopes: count(&row, "inaccessible_scopes")?,
            unsupported_scopes: count(&row, "unsupported_scopes")?,
            failed_scopes: count(&row, "failed_scopes")?,
            unobserved_scopes: count(&row, "unobserved_scopes")?,
            resources_observed: count(&row, "resources_observed")?,
            work_pending: count(&row, "work_pending")?,
        })
    }

    pub async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        let lease_ms = crate::inventory::work::keep_interval(lease_ms)?;
        let result = sqlx::query(
            "UPDATE work_queue SET lease_until=GREATEST(lease_until, \
             (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint + $3) \
             WHERE sweep_id=$1 AND scope_key=$2 AND state=1 AND generation=$4 \
             AND token IS NOT DISTINCT FROM $5 \
             AND lease_until > (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint",
        )
        .bind(lease.sweep.as_str())
        .bind(encode_scope(&lease.scope)?)
        .bind(lease_ms)
        .bind(lease.generation)
        .bind(lease.token.as_deref())
        .execute(&self.pool)
        .await?;
        if result.rows_affected() != 1 {
            return Err(StoreError::StaleLease);
        }
        Ok(())
    }
    pub async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        let generation = lease
            .generation
            .checked_add(1)
            .ok_or(StoreError::LeaseGenerationOverflow)?;
        let result = sqlx::query("UPDATE work_queue SET state=0,generation=$3,lease_until=0 WHERE sweep_id=$1 AND scope_key=$2 AND state=1 AND generation=$4 AND token IS NOT DISTINCT FROM $5")
            .bind(lease.sweep.as_str())
            .bind(encode_scope(&lease.scope)?)
            .bind(generation)
            .bind(lease.generation)
            .bind(lease.token.as_deref())
            .execute(&self.pool)
            .await?;
        if result.rows_affected() != 1 {
            return Err(StoreError::StaleLease);
        }
        Ok(())
    }
}

fn count(row: &PgRow, name: &str) -> Result<u64, StoreError> {
    u64::try_from(row.try_get::<i64, _>(name)?)
        .map_err(|_| StoreError::Invalid("negative sweep summary count"))
}
