use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{PgPool, postgres::PgPoolOptions};

use super::{
    DEADLINE,
    catalog::KIND,
    fixture::Fixture,
    peer::{Behavior, Peer, Scenario},
};

pub(super) struct Session {
    pub(super) fixture: Fixture,
    pub(super) database: TestDatabase,
    pub(super) pool: PgPool,
    pub(super) peer: Peer,
}

impl Session {
    pub(super) async fn new(
        accounts: &[String],
        pages: u16,
        rows: u16,
        behavior: Behavior,
    ) -> Result<Self> {
        Self::new_inner(accounts, pages, rows, behavior, None).await
    }

    pub(super) async fn new_probe(
        accounts: &[String],
        pages: u16,
        rows: u16,
        behavior: Behavior,
        roots: u16,
        delay_ms: u16,
        payload_bytes: u16,
    ) -> Result<Self> {
        Self::new_inner(
            accounts,
            pages,
            rows,
            behavior,
            Some((roots, delay_ms, payload_bytes)),
        )
        .await
    }

    async fn new_inner(
        accounts: &[String],
        pages: u16,
        rows: u16,
        behavior: Behavior,
        probe: Option<(u16, u16, u16)>,
    ) -> Result<Self> {
        let fixture = Fixture::create(accounts, 2)?;
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database.url())
            .await?;
        let scenario = Scenario::new(accounts, pages, rows, behavior)?;
        let inner_scenario = match probe {
            Some((roots, delay_ms, payload_bytes)) => {
                scenario.probe(roots, delay_ms, payload_bytes)?
            }
            None => scenario,
        };
        let peer = Peer::start(fixture.root.path(), inner_scenario).await?;
        Ok(Self {
            fixture,
            database,
            pool,
            peer,
        })
    }

    pub(super) async fn finish(self, result: Result<()>) -> Result<()> {
        let peer = self.peer.stop().await;
        self.pool.close().await;
        let database = self.database.finish().await;
        result?;
        peer?;
        database?;
        Ok(())
    }

    pub(super) async fn rows(&self, account: &str) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT count(*) FROM inventory.resources WHERE account=$1 AND kind=$2",
        )
        .bind(account)
        .bind(KIND)
        .fetch_one(&self.pool)
        .await?)
    }

    pub(super) async fn bucket_rows(&self, account: &str) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT count(*) FROM inventory.resources WHERE account=$1 AND region='global' AND kind=$2",
        )
        .bind(account)
        .bind(crate::fleet_e2e::catalog::BUCKET_KIND)
        .fetch_one(&self.pool)
        .await?)
    }

    pub(super) async fn manifests(&self, account: &str) -> Result<i64> {
        Ok(
            sqlx::query_scalar("SELECT count(*) FROM inventory.sweeps WHERE account=$1")
                .bind(account)
                .fetch_one(&self.pool)
                .await?,
        )
    }

    pub(super) async fn no_live_leases(&self) -> Result<()> {
        let live: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.fleet_accounts WHERE lease_until<>0",
        )
        .fetch_one(&self.pool)
        .await?;
        ensure!(live == 0, "fleet left {live} leased accounts");
        Ok(())
    }

    pub(super) async fn snapshots(&self) -> Result<Vec<Snapshot>> {
        Ok(sqlx::query_as("SELECT account,region,id,content_hash,first_seen,last_changed FROM inventory.resources WHERE kind=$1 ORDER BY account,region,id")
            .bind(KIND).fetch_all(&self.pool).await?)
    }

    pub(super) async fn resource_counts(
        &self,
        accounts: &[String],
        per_account: u64,
        instance_rows: u64,
        volume_rows: u64,
        bucket_rows: u64,
    ) -> Result<SqlResourceCounts> {
        ensure!(
            (1..=128).contains(&accounts.len()) && per_account > 0,
            "SQL count fixture bounds"
        );
        let started = Instant::now();
        let observed: Vec<ResourceCountRow> = tokio::time::timeout(
            DEADLINE,
            sqlx::query_as("SELECT account,count(*),count(*) FILTER(WHERE kind=$1 AND region<>'global'),count(*) FILTER(WHERE kind=$2 AND region<>'global'),count(*) FILTER(WHERE kind=$3 AND region='global') FROM inventory.resources GROUP BY account ORDER BY account LIMIT 129")
                .bind(KIND).bind(crate::fleet_e2e::catalog::VOLUME_KIND).bind(crate::fleet_e2e::catalog::BUCKET_KIND).fetch_all(&self.pool),
        ).await.context("SQL cardinality query exceeded fixture deadline")??;
        let mut counts = checked_counts(
            observed,
            accounts,
            per_account,
            instance_rows,
            volume_rows,
            bucket_rows,
        )?;
        counts.verification_us = started.elapsed().as_micros();
        Ok(counts)
    }

    pub(super) async fn exact_resource_ids(
        &self,
        accounts: &[String],
        workload: &super::catalog::ProbePlan,
        items_per_root: u32,
    ) -> Result<u128> {
        ensure!(
            (1..=128).contains(&accounts.len())
                && (1..=32).contains(&workload.regions.len())
                && (1..=4096).contains(&items_per_root)
                && usize::from(workload.instance_roots) == workload.regions.len()
                && (workload.volume_roots == 0
                    || usize::from(workload.volume_roots) == workload.regions.len())
                && workload.bucket_roots <= 1,
            "SQL exact resource fixture bounds"
        );
        let started = Instant::now();
        let missing: Option<(String, String, String, String)> = tokio::time::timeout(
            DEADLINE,
            sqlx::query_as(
                "WITH regions AS (
                     SELECT region, ordinal-1 AS idx
                     FROM unnest($2::text[]) WITH ORDINALITY AS r(region, ordinal)
                 ), roots AS (
                     SELECT region, idx, $4::text AS kind, 0 AS family FROM regions
                     UNION ALL
                     SELECT region, idx, $5::text, 1 FROM regions WHERE $7::bool
                     UNION ALL
                     SELECT 'global', 0, $6::text, 2 WHERE $8::bool
                 )
                 SELECT a.account, r.region, r.kind, e.id
                 FROM unnest($1::text[]) AS a(account) CROSS JOIN roots r
                 CROSS JOIN generate_series(0,$3::int-1) AS i(item)
                 CROSS JOIN LATERAL (SELECT CASE r.family
                   WHEN 0 THEN 'i-'||lpad(to_hex(i.item),8,'0')
                   WHEN 1 THEN 'vol-'||lpad(to_hex(r.idx),2,'0')||lpad(to_hex(i.item),8,'0')
                   ELSE 'arn:aws:s3:::fleet-'||a.account||'-bucket-'||lpad(i.item::text,6,'0')
                 END AS id) e
                 WHERE NOT EXISTS (
                   SELECT 1 FROM inventory.resources t
                   WHERE (t.account,t.region,t.kind,t.id)=(a.account,r.region,r.kind,e.id)
                 ) LIMIT 1",
            )
            .bind(accounts)
            .bind(&workload.regions)
            .bind(i32::try_from(items_per_root)?)
            .bind(KIND)
            .bind(super::catalog::VOLUME_KIND)
            .bind(super::catalog::BUCKET_KIND)
            .bind(workload.volume_roots != 0)
            .bind(workload.bucket_roots != 0)
            .fetch_optional(&self.pool),
        )
        .await
        .context("SQL exact resource query exceeded fixture deadline")??;
        ensure!(
            missing.is_none(),
            "SQL fixture resource missing: {missing:?}"
        );
        Ok(started.elapsed().as_micros())
    }

    pub(super) async fn first_visible_resource(&self, started: Instant) -> Result<Duration> {
        tokio::time::timeout(DEADLINE, async {
            loop {
                let ready: bool =
                    sqlx::query_scalar("SELECT to_regclass('inventory.resources') IS NOT NULL")
                        .fetch_one(&self.pool)
                        .await?;
                if ready {
                    let visible: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM inventory.resources WHERE kind=$1)",
                    )
                    .bind(KIND)
                    .fetch_one(&self.pool)
                    .await?;
                    if visible {
                        return Ok(started.elapsed());
                    }
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await?
    }
}

pub(super) type Snapshot = (String, String, String, Vec<u8>, i64, i64);

type ResourceCountRow = (String, i64, i64, i64, i64);

#[derive(serde::Serialize)]
pub(super) struct SqlResourceCounts {
    unique_stored_rows: u64,
    account_count: usize,
    per_account: Vec<SqlAccountCount>,
    verification_us: u128,
}

#[derive(serde::Serialize)]
struct SqlAccountCount {
    account: String,
    unique_stored_rows: u64,
}

fn checked_counts(
    observed: Vec<ResourceCountRow>,
    accounts: &[String],
    per_account: u64,
    instance_rows: u64,
    volume_rows: u64,
    bucket_rows: u64,
) -> Result<SqlResourceCounts> {
    ensure!(
        observed.len() == accounts.len(),
        "SQL observed a missing or extra account"
    );
    let mut expected = accounts.to_vec();
    expected.sort_unstable();
    let mut counts = SqlResourceCounts {
        unique_stored_rows: 0,
        account_count: observed.len(),
        per_account: Vec::with_capacity(observed.len()),
        verification_us: 0,
    };
    for ((account, rows, instances, volumes, buckets), current_expected) in
        observed.into_iter().zip(expected)
    {
        ensure!(
            account == current_expected,
            "SQL resource account identity differs"
        );
        let converted_rows = u64::try_from(rows)?;
        let converted_instances = u64::try_from(instances)?;
        let converted_volumes = u64::try_from(volumes)?;
        let converted_buckets = u64::try_from(buckets)?;
        let category_rows = converted_instances
            .checked_add(converted_volumes)
            .and_then(|value| value.checked_add(converted_buckets))
            .context("SQL category row count overflow")?;
        ensure!(
            converted_rows == per_account
                && converted_instances == instance_rows
                && converted_volumes == volume_rows
                && converted_buckets == bucket_rows
                && category_rows == converted_rows,
            "SQL resource cardinality differs for {account}"
        );
        counts.unique_stored_rows = counts
            .unique_stored_rows
            .checked_add(converted_rows)
            .context("SQL unique row count overflow")?;
        counts.per_account.push(SqlAccountCount {
            account,
            unique_stored_rows: converted_rows,
        });
    }
    Ok(counts)
}
