mod jobs;
mod lease;
mod reads;
mod rows;

use sqlx::{
    PgPool,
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
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(21413,1)")
            .execute(&mut *tx)
            .await?;
        // schema.sql commits atomically, so its last object proves the whole schema exists.
        // Re-running it would queue ShareLock/AccessExclusiveLock DDL on live job tables and
        // deadlock with running services that read then update a job in one transaction.
        let installed: bool = sqlx::query_scalar(
            "SELECT to_regclass('inventory.fleet_control_event_service') IS NOT NULL",
        )
        .fetch_one(&mut *tx)
        .await?;
        if !installed {
            sqlx::raw_sql(include_str!("store/schema.sql"))
                .execute(&mut *tx)
                .await?;
        }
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
}
