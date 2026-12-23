mod accounts;
mod commit;
mod completion;
mod config;
mod connection;
mod copy;
mod fleet;
mod lease;
mod outbox;
mod projection_api;
mod projection_delivery;
mod projection_read;
mod projection_state;
mod references;
mod summary;
mod url;
mod work;

pub mod schema;

pub use config::PgWriteConfig;
pub use fleet::{FleetLease, FleetOwner, PgFleetRenewal, PgFleetStore};
pub use projection_delivery::PgDelivery;
pub use projection_read::PgProjectionSnapshot;
pub use url::DatabaseUrl;
pub use work::load_work_scope_lineage;

use crate::inventory::{
    MAX_CATALOG_BYTES, SchemaRegistry, StoreError, SweepId, UnobservedScope, decode_scope_key,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

pub struct PgStore {
    pub(crate) pool: PgPool,
    statistics: work::statistics::Statistics,
    pub(crate) registry: SchemaRegistry,
    pub(crate) config: PgWriteConfig,
}

/// A read-only readiness check. Keep the connection for the later catalog
/// check or initialization, once the caller has validated its inputs.
pub struct PgStoreProbe {
    pool: PgPool,
    config: PgWriteConfig,
    ready: bool,
}

impl PgStoreProbe {
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub async fn open_or_create(
        self,
        catalog: &crate::inventory::CompleteCatalog<'_>,
    ) -> Result<PgStore, StoreError> {
        if self.ready {
            return PgStore::open_pool(self.pool, self.config, catalog).await;
        }
        let registry = SchemaRegistry::from_complete(catalog)?;
        PgStore::initialize(self.pool, registry, self.config).await
    }
}

impl PgStore {
    fn from_pool(pool: PgPool, registry: SchemaRegistry, config: PgWriteConfig) -> Self {
        Self {
            pool,
            registry,
            config,
            statistics: work::statistics::Statistics::default(),
        }
    }

    pub async fn probe(
        url: &DatabaseUrl,
        config: PgWriteConfig,
    ) -> Result<PgStoreProbe, StoreError> {
        let pool = connection::connect(url, config).await?;
        let state = match schema::state(&pool).await {
            Ok(state) => state,
            Err(error) => {
                pool.close().await;
                return Err(error);
            }
        };
        Ok(PgStoreProbe {
            pool,
            config,
            ready: state == schema::SchemaState::Ready,
        })
    }

    /// Returns the open store for a fully initialized schema. An interrupted
    /// initialization returns `None` so callers `create` (which resumes it).
    pub async fn is_ready(
        url: &DatabaseUrl,
        config: PgWriteConfig,
        local_catalog: &RuntimeCatalog<'_>,
    ) -> Result<Option<Self>, StoreError> {
        let probe = Self::probe(url, config).await?;
        if !probe.is_ready() {
            probe.pool.close().await;
            return Ok(None);
        }
        Self::open_pool(probe.pool, config, local_catalog)
            .await
            .map(Some)
    }

    pub async fn create(
        url: &DatabaseUrl,
        registry: SchemaRegistry,
        config: PgWriteConfig,
    ) -> Result<Self, StoreError> {
        Self::initialize(connection::connect(url, config).await?, registry, config).await
    }

    async fn initialize(
        pool: PgPool,
        registry: SchemaRegistry,
        config: PgWriteConfig,
    ) -> Result<Self, StoreError> {
        match schema::initialize(&pool, &registry).await {
            Ok(()) => Ok(Self::from_pool(pool, registry, config)),
            Err(error) => {
                pool.close().await;
                Err(error)
            }
        }
    }

    pub async fn create_fresh(
        url: &DatabaseUrl,
        registry: SchemaRegistry,
        config: PgWriteConfig,
    ) -> Result<Self, StoreError> {
        let pool = connection::connect(url, config).await?;
        match schema::create_fresh(&pool, &registry).await {
            Ok(()) => Ok(Self::from_pool(pool, registry, config)),
            Err(error) => {
                pool.close().await;
                Err(error)
            }
        }
    }

    /// Open a writer and update account-discovery, coordinator, and claim-index
    /// support in older schema-14 databases. Installing extensions needs DDL
    /// rights. Installing the dispersed claim index fails if it cannot
    /// immediately take a SHARE lock on work_queue. Retry after writers drain.
    /// Existing extensions are checked without DDL.
    pub async fn open(
        url: &DatabaseUrl,
        config: PgWriteConfig,
        local_catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, StoreError> {
        Self::open_pool(
            connection::connect(url, config).await?,
            config,
            local_catalog,
        )
        .await
    }

    async fn open_pool(
        pool: PgPool,
        config: PgWriteConfig,
        local_catalog: &RuntimeCatalog<'_>,
    ) -> Result<Self, StoreError> {
        let registry = match reopen(&pool, local_catalog).await {
            Ok(registry) => registry,
            Err(error) => {
                pool.close().await;
                return Err(error);
            }
        };
        Ok(Self::from_pool(pool, registry, config))
    }

    pub fn registry(&self) -> &SchemaRegistry {
        &self.registry
    }

    pub fn config(&self) -> PgWriteConfig {
        self.config
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Reads the effective session setting from the writer pool. This is a
    /// diagnostic for benchmark publication, not a collection hot-path check.
    pub async fn synchronous_commit_setting(&self) -> Result<String, StoreError> {
        Ok(sqlx::query_scalar("SHOW synchronous_commit")
            .fetch_one(&self.pool)
            .await?)
    }

    pub fn validate_catalog(&self, catalog: &[u8]) -> std::future::Ready<Result<(), StoreError>> {
        let result = if catalog.len() > MAX_CATALOG_BYTES {
            Err(StoreError::Invalid("catalog size exceeds bounds"))
        } else if Sha256::digest(catalog).as_slice() != self.registry.digest() {
            Err(StoreError::CatalogMismatch)
        } else {
            Ok(())
        };
        std::future::ready(result)
    }

    pub fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> std::future::Ready<Result<(), StoreError>> {
        std::future::ready(if catalog.source_digest() == self.registry.digest() {
            Ok(())
        } else {
            Err(StoreError::CatalogMismatch)
        })
    }

    pub async fn unobserved_scopes(
        &self,
        sweep: &SweepId,
        now_ms: i64,
    ) -> Result<Vec<UnobservedScope>, StoreError> {
        let rows = sqlx::query("SELECT scope_key,observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='unobserved' ORDER BY scope_key")
            .bind(sweep.as_str())
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter()
            .map(|row| {
                let bytes: Vec<u8> = row.try_get("scope_key")?;
                let last_observed_ms: i64 = row.try_get("observed_at")?;
                Ok(UnobservedScope {
                    scope: decode_scope_key(&bytes)?,
                    last_observed_ms,
                    age_ms: now_ms.saturating_sub(last_observed_ms).max(0),
                })
            })
            .collect()
    }

    pub async fn close(self) {
        self.pool.close().await;
    }
}

async fn reopen(
    pool: &PgPool,
    local_catalog: &RuntimeCatalog<'_>,
) -> Result<SchemaRegistry, StoreError> {
    connection::check_version(pool).await?;
    let registry = schema::load_registry(pool, local_catalog).await?;
    schema::ensure_extensions(pool).await?;
    Ok(registry)
}
