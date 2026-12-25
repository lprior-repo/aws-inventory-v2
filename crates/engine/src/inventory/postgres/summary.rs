use super::PgStore;
use crate::inventory::{
    StoreError, SweepId, SweepSummary, WorkLease, WorkSpec, work::transitions::encode_scope,
};
use sqlx::{Row, postgres::PgRow};

// An explicit endpoint exclusion isn't a failed observation. Retain its
// non-authoritative outcome for coverage inspection, not for run completion.
// `resources_observed_distinct` is frozen when a sweep terminates; -1 while it is live.
const SUMMARY: &str = "SELECT count(*) FILTER(WHERE outcome='complete') AS complete_scopes,count(*) FILTER(WHERE outcome='partial') AS partial_scopes,count(*) FILTER(WHERE outcome='inaccessible') AS inaccessible_scopes,count(*) FILTER(WHERE outcome='unsupported') AS unsupported_scopes,count(*) FILTER(WHERE outcome='failed') AS failed_scopes,count(*) FILTER(WHERE outcome='unobserved' AND detail IS DISTINCT FROM $2) AS unobserved_scopes,coalesce((SELECT resources_observed_distinct FROM sweeps WHERE sweep_id=$1 AND resources_observed_distinct>=0),(SELECT count(*) FROM (SELECT account,region,kind,id FROM resource_scopes WHERE observed_sweep=$1 GROUP BY account,region,kind,id) r)) AS resources_observed,(SELECT count(*) FROM work_queue WHERE sweep_id=$1 AND state IN(0,1)) AS work_pending FROM scope_outcomes WHERE sweep_id=$1";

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
        .bind(encode_scope(lease.scope())?)
        .bind(lease_ms)
        .bind(lease.generation)
        .bind(lease.token())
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
            .bind(encode_scope(lease.scope())?)
            .bind(generation)
            .bind(lease.generation)
            .bind(lease.token())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{
        CompleteCatalog, DatabaseUrl, PgWriteConfig, SchemaRegistry, SweepId,
    };
    use inventory_harness::postgres::{TestDatabase, admin_url};

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    async fn store() -> TestResult<(TestDatabase, PgStore)> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let catalog_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/aws-api.catalog");
        let catalog_bytes = std::fs::read(catalog_path)?;
        let catalog = CompleteCatalog::from_bytes(&catalog_bytes)?;
        let registry = SchemaRegistry::from_complete(&catalog)?;
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(database.url())?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        Ok((database, store))
    }

    #[tokio::test]
    async fn resource_count_survives_a_later_sweep_seeing_the_same_resource() -> TestResult {
        let (database, store) = store().await?;
        let s1 = SweepId::new("count-s1".to_string())?;
        let s2 = SweepId::new("count-s2".to_string())?;
        for sql in [
            "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES('count-s1','123456789012',1),('count-s2','123456789012',2)",
            "INSERT INTO inventory.resources(account,region,kind,id,content_hash,first_seen,last_changed) VALUES('123456789012','us-east-1','AWS::EC2::Instance','i-1','h',1,1)",
            "INSERT INTO inventory.resource_scopes(account,region,kind,id,scope_key,last_seen,observed_sweep) VALUES('123456789012','us-east-1','AWS::EC2::Instance','i-1','s',1,'count-s1')",
        ] {
            sqlx::query(sql).execute(&store.pool).await?;
        }
        assert_eq!(store.sweep_summary(&s1).await?.resources_observed, 1);

        let mut tx = store.pool.begin().await?;
        crate::inventory::postgres::completion::record_terminal(&mut tx, &s1, 2).await?;
        tx.commit().await?;
        sqlx::query("UPDATE inventory.resource_scopes SET observed_sweep='count-s2'")
            .execute(&store.pool)
            .await?;

        assert_eq!(store.sweep_summary(&s1).await?.resources_observed, 1);
        assert_eq!(store.sweep_summary(&s2).await?.resources_observed, 1);
        store.close().await;
        database.finish().await?;
        Ok(())
    }
}
