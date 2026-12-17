use inventory_assessment::snapshot::s09::ScopeEvidence;
use inventory_core::inventory::ScopeOutcome;
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::pg::Database;
use sqlx::PgPool;
use std::error::Error;
use std::time::Duration;

pub type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub const ACCOUNT: &str = "123456789012";
pub const PARTITION: &str = "aws";

const SCHEMA: [&str; 6] = [
    "CREATE SCHEMA inventory",
    "CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL)",
    "INSERT INTO inventory.metadata(key,value) VALUES('schema_version',convert_to('14','UTF8'))",
    "CREATE TABLE inventory.resources(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,name text,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,PRIMARY KEY(account,region,kind,id))",
    "CREATE TABLE inventory.sweeps(sweep_id text PRIMARY KEY,account text NOT NULL,partition text NOT NULL DEFAULT 'aws',started_at bigint NOT NULL,ended_at bigint NOT NULL DEFAULT 0,completed bigint NOT NULL DEFAULT 0)",
    "CREATE TABLE inventory.scope_outcomes(sweep_id text NOT NULL,scope_key bytea NOT NULL,outcome text NOT NULL,observed_at bigint NOT NULL,detail text CHECK(detail IS NULL OR octet_length(detail)<=1024),PRIMARY KEY(sweep_id,scope_key))",
];

pub struct Fixture {
    database: TestDatabase,
    pub pool: PgPool,
}

impl Fixture {
    pub async fn empty() -> TestResult<Self> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPool::connect(database.url()).await?;
        for statement in SCHEMA {
            sqlx::query(statement).execute(&pool).await?;
        }
        Ok(Self { database, pool })
    }

    pub async fn reader(&self, max_connections: u32) -> TestResult<Database> {
        Ok(
            Database::open_configured(self.database.url(), max_connections, Duration::from_secs(5))
                .await?,
        )
    }

    pub async fn sweep(
        &self,
        sweep_id: &str,
        partition: &str,
        started_at: i64,
        ended_at: i64,
        completed: i64,
    ) -> TestResult {
        sqlx::query(
            "INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at,ended_at,completed)
             VALUES($1,$2,$3,$4,$5,$6)",
        )
        .bind(sweep_id)
        .bind(ACCOUNT)
        .bind(partition)
        .bind(started_at)
        .bind(ended_at)
        .bind(completed)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn complete_sweep(&self, sweep_id: &str, ended_at: i64) -> TestResult {
        let done =
            sqlx::query("UPDATE inventory.sweeps SET ended_at=$2,completed=1 WHERE sweep_id=$1")
                .bind(sweep_id)
                .bind(ended_at)
                .execute(&self.pool)
                .await?;
        check_eq!(done.rows_affected(), 1);
        Ok(())
    }

    pub async fn outcome(
        &self,
        sweep_id: &str,
        key: &[u8],
        outcome: &str,
        observed_at: i64,
        detail: Option<&str>,
    ) -> TestResult {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
             VALUES($1,$2,$3,$4,$5)",
        )
        .bind(sweep_id)
        .bind(key)
        .bind(outcome)
        .bind(observed_at)
        .bind(detail)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn set_outcome(
        &self,
        sweep_id: &str,
        key: &[u8],
        outcome: &str,
        observed_at: i64,
        detail: Option<&str>,
    ) -> TestResult {
        let done = sqlx::query(
            "UPDATE inventory.scope_outcomes SET outcome=$3,observed_at=$4,detail=$5
             WHERE sweep_id=$1 AND scope_key=$2",
        )
        .bind(sweep_id)
        .bind(key)
        .bind(outcome)
        .bind(observed_at)
        .bind(detail)
        .execute(&self.pool)
        .await?;
        check_eq!(done.rows_affected(), 1);
        Ok(())
    }

    pub async fn finish(self) -> TestResult {
        self.pool.close().await;
        self.database.finish().await?;
        Ok(())
    }
}

pub const fn text(outcome: ScopeOutcome) -> &'static str {
    match outcome {
        ScopeOutcome::Complete => "complete",
        ScopeOutcome::Partial => "partial",
        ScopeOutcome::Inaccessible => "inaccessible",
        ScopeOutcome::Unsupported => "unsupported",
        ScopeOutcome::Failed => "failed",
        ScopeOutcome::Unobserved => "unobserved",
    }
}

pub async fn wait_for_outcome_read(pool: &PgPool) -> Result<(), sqlx::Error> {
    for _ in 0..4096 {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted
             AND relation='inventory.scope_outcomes'::regclass AND mode='AccessShareLock'
             AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))",
        )
        .fetch_one(pool)
        .await?;
        if waiting {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
    Err(sqlx::Error::Protocol(
        "reader never reached scope outcomes".into(),
    ))
}

pub async fn reacquire(database: &Database) -> TestResult {
    database.snapshot().await?.rollback().await?;
    Ok(())
}

pub fn only<'r, 'a>(rows: &'r [ScopeEvidence<'a>]) -> TestResult<&'r ScopeEvidence<'a>> {
    match rows {
        [row] => Ok(row),
        _ => Err(format!("expected one row, found {}", rows.len()).into()),
    }
}

pub fn owned(keys: &[&[u8]]) -> Vec<Vec<u8>> {
    keys.iter().map(|key| key.to_vec()).collect()
}
