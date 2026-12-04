mod jobs;
mod lease;
mod reads;
mod rows;

use sqlx::{
    Connection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::time::Duration;

use crate::{Contract, Error, Id, Job, Options, Result, ServiceName};

#[derive(Clone)]
pub struct ControlStore {
    pool: PgPool,
    name: ServiceName,
    contract: Contract,
    options: Options,
}

/// Unforgeable in safe callers; every state-changing method rechecks it in SQL.
#[derive(Clone, Debug)]
pub struct Lease {
    name: ServiceName,
    owner: Id,
    epoch: i64,
}

impl Lease {
    pub fn service(&self) -> &ServiceName {
        &self.name
    }
    pub fn epoch(&self) -> i64 {
        self.epoch
    }
}

#[derive(Clone, Debug)]
pub struct Claim {
    pub job: Job,
    owner: Id,
    epoch: i64,
}

impl ControlStore {
    /// Creates additive control tables in the inventory schema. Database URLs
    /// are parsed without including their secrets in returned error messages.
    pub async fn open(
        url: &str,
        name: ServiceName,
        contract: Contract,
        options: Options,
    ) -> Result<Self> {
        if url.len() > 8192 || !(url.starts_with("postgres://") || url.starts_with("postgresql://"))
        {
            return Err(Error::Invalid("PostgreSQL URL"));
        }
        let connect = url
            .parse::<PgConnectOptions>()
            .map_err(|_| Error::Connect)?;
        let timeout = options.spec().database_timeout_ms.to_string();
        let pool = PgPoolOptions::new()
            .max_connections(u32::from(options.spec().connections))
            .acquire_timeout(Duration::from_millis(u64::from(options.spec().database_timeout_ms)))
            .after_connect(move |connection, _| {
                let timeout = timeout.clone();
                Box::pin(async move {
                    sqlx::query("SELECT set_config('statement_timeout',$1,false), set_config('lock_timeout',$1,false), set_config('idle_in_transaction_session_timeout',$1,false), set_config('application_name','inventory-control',false), set_config('default_transaction_isolation','read committed',false)")
                        .bind(timeout).execute(connection).await?;
                    Ok(())
                })
            })
            .connect_with(connect).await.map_err(|_| Error::Connect)?;
        let store = Self {
            pool,
            name,
            contract,
            options,
        };
        let timeout = Duration::from_millis(u64::from(store.options.spec().database_timeout_ms));
        let initialized = tokio::time::timeout(timeout, store.initialize())
            .await
            .map_err(|_| Error::Deadline)
            .and_then(std::convert::identity);
        if let Err(error) = initialized {
            if tokio::time::timeout(timeout, store.pool.close())
                .await
                .is_err()
            {
                tracing::warn!("control pool close exceeded its initialization deadline");
            }
            return Err(error);
        }
        Ok(store)
    }

    pub fn name(&self) -> &ServiceName {
        &self.name
    }
    pub fn contract(&self) -> Contract {
        self.contract
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }

    async fn initialize(&self) -> Result<()> {
        // A session lock serializes schema upgrades, including the concurrent index build
        // below, which PostgreSQL forbids inside the schema transaction.
        let mut lock_connection = self.pool.acquire().await?;
        // If initialization is cancelled while the session lock is held, discard this
        // connection rather than returning a lock-bearing session to the pool.
        lock_connection.close_on_drop();
        // Do not wait inside pg_advisory_lock: the waiting SQL statement itself
        // would hold a virtual transaction and make CREATE INDEX CONCURRENTLY wait
        // for the very opener that is blocked behind this lock.
        loop {
            let acquired: bool =
                sqlx::query_scalar("SELECT pg_try_advisory_lock(21413,1)")
                    .fetch_one(&mut *lock_connection)
                    .await?;
            if acquired {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let initialized = async {
            // schema.sql commits atomically, so its event-service index proves initial installation.
            // Do not replay the full DDL on an existing database: it can queue locks on live
            // job/event tables and deadlock with transactions that read then update a job.
            let installed: bool = sqlx::query_scalar(
                "SELECT to_regclass('inventory.fleet_control_event_service') IS NOT NULL",
            )
            .fetch_one(&mut *lock_connection)
            .await?;
            if !installed {
                let mut tx = (&mut *lock_connection).begin().await?;
                sqlx::raw_sql(include_str!("store/schema.sql"))
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
            }
            self.ensure_event_job_index(&mut lock_connection).await?;

            let mut tx = (&mut *lock_connection).begin().await?;
            sqlx::query("INSERT INTO inventory.fleet_control_services(name,contract) VALUES($1,$2) ON CONFLICT(name) DO NOTHING")
                .bind(self.name.as_str()).bind(self.contract.bytes().as_slice()).execute(&mut *tx).await?;
            let found: Vec<u8> = sqlx::query_scalar(
                "SELECT contract FROM inventory.fleet_control_services WHERE name=$1",
            )
            .bind(self.name.as_str())
            .fetch_one(&mut *tx)
            .await?;
            if found.as_slice() != self.contract.bytes() {
                return Err(Error::ContractMismatch);
            }
            tx.commit().await?;
            Ok(())
        }
        .await;
        let unlocked = sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock(21413,1)")
            .fetch_one(&mut *lock_connection)
            .await;
        match (initialized, unlocked) {
            (Err(error), _) => Err(error),
            (Ok(()), Err(error)) => Err(error.into()),
            (Ok(()), Ok(true)) => Ok(()),
            (Ok(()), Ok(false)) => Err(Error::Invalid("control schema lock was not held")),
        }
    }

    async fn ensure_event_job_index(
        &self,
        connection: &mut sqlx::pool::PoolConnection<sqlx::Postgres>,
    ) -> Result<()> {
        let valid: bool = sqlx::query_scalar(
            "SELECT COALESCE((SELECT indisvalid FROM pg_index WHERE indexrelid=to_regclass('inventory.fleet_control_event_job')),false)",
        )
        .fetch_one(&mut **connection)
        .await?;
        if valid {
            return Ok(());
        }
        let exists: bool = sqlx::query_scalar(
            "SELECT to_regclass('inventory.fleet_control_event_job') IS NOT NULL",
        )
        .fetch_one(&mut **connection)
        .await?;
        if exists {
            sqlx::raw_sql("DROP INDEX CONCURRENTLY IF EXISTS inventory.fleet_control_event_job")
                .execute(&mut **connection)
                .await?;
        }
        sqlx::raw_sql(
            "CREATE INDEX CONCURRENTLY IF NOT EXISTS fleet_control_event_job ON inventory.fleet_control_events(service,job)",
        )
        .execute(&mut **connection)
        .await?;
        Ok(())
    }
}
