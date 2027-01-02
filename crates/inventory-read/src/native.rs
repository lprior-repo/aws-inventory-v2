mod clock;
mod types;

pub use types::{
    NativeFilter, NativeHeader, NativeHeaderPage, NativePageBudget, NativeReadContract,
    NativeReadOptions,
};

use std::str::FromStr;

use inventory_core::inventory::ResourceKey;
use sqlx::postgres::PgConnectOptions;

use crate::error::StoreError;
use crate::model::StoredResource;
use crate::pg;
use clock::SnapshotClock;

#[derive(Debug, thiserror::Error)]
pub enum NativeReadError {
    #[error("invalid native reader connection or time budget")]
    Options,
    #[error("native reader requires a PostgreSQL URL")]
    Backend,
    #[error("invalid bounded resource filter")]
    Filter,
    #[error("page budget requires 1..=1000 rows and 1 KiB..=16 MiB")]
    PageBudget,
    #[error("a resource exceeds the requested retained-byte budget")]
    ResourceBudget,
    #[error("snapshot deadline exceeded or snapshot is no longer usable")]
    SnapshotExpired,
    #[error("native database read contract is missing or malformed")]
    Contract,
    #[error(transparent)]
    View(#[from] StoreError),
    #[error("native PostgreSQL read failed")]
    Sql(#[source] sqlx::Error),
}

impl From<sqlx::Error> for NativeReadError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sql(error)
    }
}

pub struct NativeReader {
    database: pg::Database,
    options: NativeReadOptions,
    endpoint_host: String,
    endpoint_port: u16,
}

pub struct NativeSnapshot {
    inner: Option<pg::Snapshot>,
    clock: SnapshotClock,
    contract: NativeReadContract,
}

impl NativeReader {
    pub async fn open(target: &str, options: NativeReadOptions) -> Result<Self, NativeReadError> {
        let resolved_options = options.validate()?;
        if target.len() > 8_192 || !crate::model::is_postgres_url(target) {
            return Err(NativeReadError::Backend);
        }
        let connection =
            PgConnectOptions::from_str(target).map_err(|_| NativeReadError::Backend)?;
        let endpoint_host = connection.get_host().to_owned();
        let endpoint_port = connection.get_port();
        let database = pg::Database::open_configured(
            target,
            resolved_options.max_connections,
            resolved_options.acquire_timeout,
        )
        .await?;
        Ok(Self {
            database,
            options: resolved_options,
            endpoint_host,
            endpoint_port,
        })
    }

    pub async fn snapshot(&self) -> Result<NativeSnapshot, NativeReadError> {
        let clock = SnapshotClock::start(self.options.max_snapshot_age)?;
        let (inner, mut contract) = clock
            .bound(self.database.native_snapshot(self.options))
            .await??;
        contract.endpoint_host.clone_from(&self.endpoint_host);
        contract.endpoint_port = self.endpoint_port;
        Ok(NativeSnapshot {
            inner: Some(inner),
            clock,
            contract,
        })
    }

    pub(crate) async fn scope_freshness(
        &self,
        now_ms: i64,
        limit: usize,
    ) -> Result<crate::model::ScopeFreshnessReport, NativeReadError> {
        crate::model::validate_page_limit(limit)?;
        let mut native = self.snapshot().await?;
        let mut snapshot = native.take()?;
        native
            .clock
            .bound(async {
                let report = snapshot.scope_freshness(now_ms, limit).await?;
                snapshot.finish().await?;
                Ok(report)
            })
            .await?
    }

    pub(crate) async fn scope_freshness_matching(
        &self,
        now_ms: i64,
        limit: usize,
        query: &crate::model::ScopeFreshnessQuery,
    ) -> Result<crate::model::ScopeFreshnessReport, NativeReadError> {
        crate::model::validate_page_limit(limit)?;
        let mut native = self.snapshot().await?;
        let mut snapshot = native.take()?;
        native
            .clock
            .bound(async {
                let report = snapshot
                    .scope_freshness_matching(now_ms, limit, query)
                    .await?;
                snapshot.finish().await?;
                Ok(report)
            })
            .await?
    }

    pub(crate) async fn scope_coverage(
        &self,
        now_ms: i64,
        limit: usize,
    ) -> Result<crate::model::ScopeCoverageReport, NativeReadError> {
        crate::model::validate_page_limit(limit)?;
        let mut native = self.snapshot().await?;
        let mut snapshot = native.take()?;
        native
            .clock
            .bound(async {
                let report = snapshot
                    .scope_coverage(now_ms, limit, &Default::default())
                    .await?;
                snapshot.finish().await?;
                Ok(report)
            })
            .await?
    }

    pub async fn close(&self) {
        self.database.close().await;
    }
}

impl NativeSnapshot {
    #[must_use]
    pub fn contract(&self) -> &NativeReadContract {
        &self.contract
    }

    pub async fn reviewed_catalog(&mut self) -> Result<Option<Vec<u8>>, NativeReadError> {
        let mut snapshot = self.take()?;
        let result = self.clock.bound(snapshot.reviewed_catalog()).await?;
        self.finish_read(snapshot, result.map_err(NativeReadError::from))
    }

    pub async fn scope_observation(
        &mut self,
        scope: &inventory_core::inventory::ScopeKey,
    ) -> Result<Option<pg::LatestScopeObservation>, NativeReadError> {
        let mut snapshot = self.take()?;
        let result = self
            .clock
            .bound(snapshot.latest_scope_observation(scope))
            .await?;
        self.finish_read(snapshot, result.map_err(NativeReadError::from))
    }

    pub async fn latest_scope_outcomes(
        &mut self,
        filter: &pg::ScopeOutcomeFilter<'_>,
        after: Option<&[u8]>,
        limit: usize,
    ) -> Result<pg::ScopeOutcomePage, NativeReadError> {
        pg::scope_outcome_binds(filter, after, limit)?;
        let mut snapshot = self.take()?;
        let result = self
            .clock
            .bound(snapshot.latest_scope_outcomes(filter, after, limit))
            .await?;
        self.finish_read(snapshot, result.map_err(NativeReadError::from))
    }

    pub async fn page(
        &mut self,
        filter: &NativeFilter,
        after: Option<&ResourceKey>,
        budget: NativePageBudget,
    ) -> Result<NativeHeaderPage, NativeReadError> {
        filter.validate()?;
        let resolved_budget = budget.validate()?;
        if after.is_some_and(|key| !filter.permits_key(key)) {
            return Err(NativeReadError::Filter);
        }
        let mut snapshot = self.take()?;
        let result = self
            .clock
            .bound(snapshot.native_page(filter, after, resolved_budget))
            .await?;
        self.finish_read(snapshot, result)
    }

    pub async fn detail(
        &mut self,
        filter: &NativeFilter,
        key: &ResourceKey,
        max_bytes: usize,
    ) -> Result<Option<StoredResource>, NativeReadError> {
        filter.validate()?;
        if !(1_024..=33_554_432).contains(&max_bytes) {
            return Err(NativeReadError::ResourceBudget);
        }
        if !filter.permits_key(key) {
            return Ok(None);
        }
        let mut snapshot = self.take()?;
        let result = self
            .clock
            .bound(snapshot.native_detail(filter, key, max_bytes))
            .await?;
        self.finish_read(snapshot, result)
    }

    pub async fn finish(mut self) -> Result<(), NativeReadError> {
        let snapshot = self.take()?;
        self.clock.bound(snapshot.finish()).await??;
        Ok(())
    }

    pub async fn details(
        &mut self,
        filter: &NativeFilter,
        keys: &[ResourceKey],
        max_resource_bytes: usize,
        max_page_bytes: usize,
    ) -> Result<Vec<StoredResource>, NativeReadError> {
        filter.validate()?;
        if keys.len() > 1_000
            || !(1_024..=33_554_432).contains(&max_resource_bytes)
            || !(1_024..=67_108_864).contains(&max_page_bytes)
            || keys.iter().any(|key| !filter.permits_key(key))
            || keys.iter().collect::<std::collections::BTreeSet<_>>().len() != keys.len()
        {
            return Err(NativeReadError::ResourceBudget);
        }
        let mut snapshot = self.take()?;
        let result = self
            .clock
            .bound(snapshot.native_details(filter, keys, max_resource_bytes, max_page_bytes))
            .await?;
        self.finish_read(snapshot, result)
    }

    fn finish_read<T>(
        &mut self,
        snapshot: pg::Snapshot,
        result: Result<T, NativeReadError>,
    ) -> Result<T, NativeReadError> {
        if matches!(result, Ok(_) | Err(NativeReadError::ResourceBudget)) {
            self.inner = Some(snapshot);
        }
        result
    }

    fn take(&mut self) -> Result<pg::Snapshot, NativeReadError> {
        if self.clock.expired() {
            self.inner.take();
            return Err(NativeReadError::SnapshotExpired);
        }
        self.inner.take().ok_or(NativeReadError::SnapshotExpired)
    }
}
