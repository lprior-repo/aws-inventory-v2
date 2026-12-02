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
        Self::new_probe(accounts, pages, rows, behavior, 1, 0, 0).await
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
        let fixture = Fixture::create(accounts)?;
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database.url())
            .await?;
        let scenario = Scenario::new(accounts, pages, rows, behavior)?.probe(
            roots,
            delay_ms,
            payload_bytes,
        )?;
        let peer = Peer::start(fixture.root.path(), scenario).await?;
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
    ) -> Result<SqlResourceCounts> {
        ensure!(
            (1..=128).contains(&accounts.len()) && per_account > 0,
            "SQL count fixture bounds"
        );
        let started = Instant::now();
        let observed: Vec<ResourceCountRow> = tokio::time::timeout(
            DEADLINE,
            sqlx::query_as("SELECT account,count(*),count(*) FILTER(WHERE kind=$1 AND region='global') FROM inventory.resources GROUP BY account ORDER BY account LIMIT 129")
                .bind(KIND).fetch_all(&self.pool),
        ).await.context("SQL cardinality query exceeded fixture deadline")??;
        let mut counts = checked_counts(observed, accounts, per_account)?;
        counts.verification_us = started.elapsed().as_micros();
        Ok(counts)
    }

    pub(super) async fn exact_resource_ids(
        &self,
        accounts: &[String],
        roots: u16,
        items_per_root: u32,
    ) -> Result<u128> {
        ensure!(
            (1..=128).contains(&accounts.len())
                && (1..=64).contains(&roots)
                && (1..=4096).contains(&items_per_root),
            "SQL exact resource fixture bounds"
        );
        let started = Instant::now();
        // The peer independently formats each page's identities in Rust. The
        // existing scoped-cardinality check and unique resource PK exclude extras.
        let missing: Option<(String, String)> = tokio::time::timeout(
            DEADLINE,
            sqlx::query_as(
                "SELECT a.account, e.id
                 FROM unnest($1::text[]) AS a(account)
                 CROSS JOIN generate_series(0,$2::int-1) AS r(root)
                 CROSS JOIN generate_series(0,$3::int-1) AS i(item)
                 CROSS JOIN LATERAL (SELECT
                   CASE WHEN root=0 THEN 'item-'
                   ELSE 'root-'||lpad(root::text,2,'0')||'-item-' END
                   ||lpad(item::text,6,'0') AS id) AS e
                 WHERE NOT EXISTS (
                   SELECT 1 FROM inventory.resources AS t WHERE t.account=a.account
                   AND t.region='global' AND t.kind=$4 AND t.id=e.id
                 ) LIMIT 1",
            )
            .bind(accounts)
            .bind(i32::from(roots))
            .bind(i32::try_from(items_per_root)?)
            .bind(KIND)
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

type ResourceCountRow = (String, i64, i64);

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
    for ((account, rows, matching_scope), expected) in observed.into_iter().zip(expected) {
        ensure!(account == expected, "SQL resource account identity differs");
        ensure!(
            rows == matching_scope,
            "SQL resource escaped fixture kind/region"
        );
        let rows = u64::try_from(rows)?;
        ensure!(
            rows == per_account,
            "SQL unique stored row count differs for {account}"
        );
        counts.unique_stored_rows = counts
            .unique_stored_rows
            .checked_add(rows)
            .context("SQL unique row count overflow")?;
        counts.per_account.push(SqlAccountCount {
            account,
            unique_stored_rows: rows,
        });
    }
    Ok(counts)
}
