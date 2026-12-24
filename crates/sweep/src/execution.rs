pub(crate) mod availability;
pub(crate) mod bootstrap;
use bootstrap::{bootstrap_account, discover_regions};
mod collection;
pub use collection::{BootstrapCatalog, PreparedSweep, StandaloneTransport};
#[path = "execution/draining.rs"]
mod draining;
use draining::*;
mod slice;
use slice::SliceBudget;
pub(crate) mod discovery;
mod evidence;
mod lambda;
pub(crate) mod page;
mod quota;
pub use quota::AccountQuotaState;
mod resolved_endpoints;
pub(crate) mod routing;
mod scheduler;
mod shared;
pub use shared::{AccountSweepSummary, ResumeMode, SharedSweep, SharedSweepConfig, SweepTarget};
#[cfg(test)]
pub(crate) mod test_catalog;
#[cfg(test)]
mod test_transport;
#[cfg(test)]
mod tests;

use std::{
    future::Future,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncReadExt;

use crate::CredentialSource;
use futures_util::{StreamExt, stream};
use inventory_core::{
    catalog::runtime::{CallablePlan, PlanPurpose, PlanScope, RuntimeCatalog},
    inventory::{AccountId, OperationId, Region, RegionId, ScopeKey, ServiceId},
};
use inventory_engine::{
    inventory::{
        InventoryStore, ProjectionStore, SweepId, SweepPartition, SweepPlan, SweepSelection,
        SweepSelectionMode, WorkSpec,
    },
    limiter::{ApiExecutor, ExecutorConfig},
};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, IDLE_TIMEOUT_RANGE, SharedHttpClient, Statistics,
    StatisticsHandle, shared_http_client,
};

use super::{ScopeOutcomes, SweepConfig, SweepError, SweepSummary, call, input, record};

const LEASE_MARGIN_MS: u64 = 30_000;
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
const DEFAULT_POOL_IDLE_PER_HOST: usize = usize::MAX;
const DEFAULT_RESPONSE_BODY_LIMIT: usize = 8_388_608;
const MAX_RESPONSE_BODY_LIMIT: usize = 64 * 1_048_576;
pub(super) struct BootstrapContext<'a, 'catalog, C: CredentialSource> {
    pub catalog: &'a RuntimeCatalog<'catalog>,
    pub services: std::sync::Arc<inventory_wire::Services<'catalog>>,
    pub client: &'a Context,
    pub executor: &'a ApiExecutor,
    pub home: &'a RegionId,
    pub config: &'a SweepConfig,
    pub metrics: &'a crate::metrics::Accumulators,
    pub dispatch: &'a inventory_sdk_runtime::dispatch::Gate,
    pub resolved_endpoints: &'a resolved_endpoints::ResolvedEndpoints,
    pub shutdown_grace: Duration,
    pub _credential_source: std::marker::PhantomData<&'a C>,
    pub cooperative_pages: bool,
}

pub(super) struct RuntimeContext<'a, 'catalog, C: CredentialSource, S: InventoryStore> {
    pub bootstrap: BootstrapContext<'a, 'catalog, C>,
    pub store: &'a S,
    pub account: AccountId,
    pub lease_ms: i64,
    pub endpoints: discovery::EndpointCache,
    pub consumers: page::consumer_index::ConsumerIndexRef<'a, 'catalog>,
    child_scope_census: std::sync::Mutex<std::collections::BTreeSet<ScopeKey>>,
    bulk_lambda: Option<inventory_core::record::FieldId>,
    lambda_versions: Option<lambda::Versions>,
    evidence: evidence::Evidence,
    lead_roots: std::sync::OnceLock<std::collections::HashSet<ScopeKey>>,
    page_slots: Option<&'a shared::PageSlots>,
    pub progress: &'a crate::control::Progress,
}

pub async fn run<S: InventoryStore + ProjectionStore>(
    catalog: &RuntimeCatalog<'_>,
    store: &S,
    config: SweepConfig,
    credentials: &impl CredentialSource,
    control: crate::SweepControl,
) -> Result<SweepSummary, SweepError> {
    // Existing callers already have a store. Reject a mismatched catalog
    // before contacting AWS, as before.
    store.validate_runtime_catalog(catalog).await?;
    PreparedSweep::prepare(catalog, config, credentials, control)
        .await?
        .run_validated(store)
        .await
}

/// Run a fresh sweep against a collection store without consulting graph
/// projection state. The caller owns persistence and any later publication.
/// A zero `graph_pending` in this summary means that no outbox was consulted.
#[cfg(feature = "memory-shadow")]
pub async fn run_fresh_collection<S: InventoryStore>(
    catalog: &RuntimeCatalog<'_>,
    store: &S,
    config: SweepConfig,
    credentials: &impl CredentialSource,
    control: crate::SweepControl,
) -> Result<SweepSummary, SweepError> {
    if config.resume {
        return Err(SweepError::InvalidConfig(
            "fresh collection cannot resume an earlier sweep",
        ));
    }
    store.validate_runtime_catalog(catalog).await?;
    PreparedSweep::prepare(catalog, config, credentials, control)
        .await?
        .collect(store, std::future::ready(Ok(0)))
        .await
}

/// Resolve the account identity behind `credentials` without touching the store.
pub async fn resolve_account(
    catalog: &RuntimeCatalog<'_>,
    config: &SweepConfig,
    credentials: &impl CredentialSource,
) -> Result<AccountId, SweepError> {
    let services = std::sync::Arc::new(
        inventory_wire::Services::from_runtime(catalog)
            .map_err(|_| SweepError::Operation("wire service catalog could not be initialized"))?,
    );
    let runtime = collection::Resources::new(
        config,
        credentials,
        tokio_util::sync::CancellationToken::new(),
    )
    .await?;
    let bootstrap = runtime.bootstrap(catalog, config, credentials, &services);
    bootstrap_account(&bootstrap).await
}

fn _run_is_send<'a, S, C>(
    catalog: &'a RuntimeCatalog<'a>,
    store: &'a S,
    config: SweepConfig,
    credentials: &'a C,
    control: crate::SweepControl,
) -> impl Future<Output = Result<SweepSummary, SweepError>> + Send + 'a
where
    S: InventoryStore + ProjectionStore + Sync,
    C: CredentialSource + Sync,
{
    run(catalog, store, config, credentials, control)
}

impl SweepConfig {
    pub fn validate_transport_overrides(&self) -> Result<(), SweepError> {
        pool_settings(self).map(|_| ())
    }
}

async fn transport_options(
    config: &SweepConfig,
    connect_timeout: Option<Duration>,
) -> Result<HttpClientOptions, SweepError> {
    if let Some(timeout) = connect_timeout
        && !(Duration::from_millis(1)..=collection::REQUEST_DEADLINE).contains(&timeout)
    {
        return Err(SweepError::InvalidConfig(
            "connection setup timeout must be between 1 ms and 30 seconds",
        ));
    }
    let (idle_timeout, max_idle_per_host) = pool_settings(config)?;
    let extra_ca_pem = match config.regional_emulators.as_ref() {
        Some(routes) => Some(regional_ca_bundle(routes).await?),
        None => None,
    };
    let mut options = match extra_ca_pem {
        Some(pem) => {
            http_client_options_with_ca(idle_timeout, max_idle_per_host, Some(pem)).await?
        }
        None => {
            http_client_options(idle_timeout, max_idle_per_host, config.ca_bundle.as_deref())
                .await?
        }
    };
    if let Some(timeout) = connect_timeout {
        options.connect_timeout = timeout;
    }
    Ok(options)
}

async fn regional_ca_bundle(routes: &crate::RegionalEmulators) -> Result<Vec<u8>, SweepError> {
    const MAX_CA_BUNDLE_BYTES: usize = 1_048_576;
    let mut combined = Vec::new();
    for path in routes.ca_bundle_paths() {
        let file = tokio::fs::File::open(path)
            .await
            .map_err(|_| SweepError::InvalidConfig("CA bundle could not be read"))?;
        let mut pem = Vec::new();
        file.take(u64::try_from(MAX_CA_BUNDLE_BYTES + 1).unwrap_or(u64::MAX))
            .read_to_end(&mut pem)
            .await
            .map_err(|_| SweepError::InvalidConfig("CA bundle could not be read"))?;
        if pem.len() > MAX_CA_BUNDLE_BYTES
            || combined
                .len()
                .checked_add(pem.len())
                .is_none_or(|length| length > MAX_CA_BUNDLE_BYTES)
        {
            return Err(SweepError::InvalidConfig(
                "combined CA bundles exceed 1 MiB",
            ));
        }
        combined.extend_from_slice(&pem);
        combined.push(b'\n');
    }
    Ok(combined)
}

async fn http_client_options_with_ca(
    idle_timeout: Duration,
    max_idle_per_host: usize,
    ca_bundle: Option<Vec<u8>>,
) -> Result<HttpClientOptions, SweepError> {
    Ok(HttpClientOptions {
        pool_idle_timeout: Some(idle_timeout),
        max_idle_per_host,
        max_connections: None,
        connect_timeout: inventory_sdk_runtime::DEFAULT_CONNECT_TIMEOUT,
        native_roots: true,
        extra_ca_pem: ca_bundle,
        upstream: None,
    })
}

pub(super) async fn http_client_options(
    idle_timeout: Duration,
    max_idle_per_host: usize,
    ca_bundle: Option<&std::path::Path>,
) -> Result<HttpClientOptions, SweepError> {
    let extra_ca_pem = match ca_bundle {
        Some(path) => {
            const MAX_CA_BUNDLE_BYTES: u64 = 1024 * 1024;
            let file = tokio::fs::File::open(path)
                .await
                .map_err(|_| SweepError::InvalidConfig("CA bundle could not be read"))?;
            let mut contents = Vec::new();
            file.take(MAX_CA_BUNDLE_BYTES + 1)
                .read_to_end(&mut contents)
                .await
                .map_err(|_| SweepError::InvalidConfig("CA bundle could not be read"))?;
            if u64::try_from(contents.len()).is_ok_and(|length| length > MAX_CA_BUNDLE_BYTES) {
                return Err(SweepError::InvalidConfig("CA bundle exceeds 1 MiB"));
            }
            Some(contents)
        }
        None => None,
    };
    Ok(HttpClientOptions {
        pool_idle_timeout: Some(idle_timeout),
        max_idle_per_host,
        max_connections: None,
        connect_timeout: inventory_sdk_runtime::DEFAULT_CONNECT_TIMEOUT,
        native_roots: true,
        extra_ca_pem,
        upstream: None,
    })
}

fn pool_settings(config: &SweepConfig) -> Result<(Duration, usize), SweepError> {
    let idle_timeout = match config.idle_timeout {
        Some(idle) if !IDLE_TIMEOUT_RANGE.contains(&idle) => {
            return Err(SweepError::InvalidIdleTimeout {
                millis: idle.as_millis(),
                min_ms: IDLE_TIMEOUT_RANGE.start().as_millis(),
                max_ms: IDLE_TIMEOUT_RANGE.end().as_millis(),
            });
        }
        Some(idle) => idle,
        None => DEFAULT_IDLE_TIMEOUT,
    };
    let pool_idle_per_host = match config.pool_idle_per_host {
        Some(given) if given == 0 => {
            return Err(SweepError::InvalidPoolIdlePerHost { given, min: 1 });
        }
        Some(given) => given,
        None => DEFAULT_POOL_IDLE_PER_HOST,
    };
    Ok((idle_timeout, pool_idle_per_host))
}

fn executor_config() -> ExecutorConfig {
    ExecutorConfig::default()
}

fn lease_budget(settings: ExecutorConfig) -> Result<i64, SweepError> {
    let (attempt_time, backoff) = attempt_budget(settings)?;
    let total = attempt_time
        .checked_add(backoff)
        .and_then(|value| value.checked_add(LEASE_MARGIN_MS))
        .ok_or(SweepError::Operation("executor lease budget overflow"))?;
    i64::try_from(total)
        .map_err(|_| SweepError::Operation("executor lease budget exceeds storage range"))
}

fn attempt_budget(settings: ExecutorConfig) -> Result<(u64, u64), SweepError> {
    let attempts = u64::from(settings.max_attempts);
    let attempt_time = settings
        .attempt_timeout_ms
        .checked_add(inventory_engine::limiter::MAX_RETRY_AFTER_MS)
        .and_then(|value| value.checked_add(1_000))
        .and_then(|value| value.checked_mul(attempts))
        .ok_or(SweepError::Operation("executor attempt budget overflow"))?;
    let backoff = settings
        .max_backoff_ms
        .checked_mul(attempts.saturating_sub(1))
        .ok_or(SweepError::Operation("executor backoff budget overflow"))?;
    Ok((attempt_time, backoff))
}

async fn supervise(
    executor: &ApiExecutor,
    collection: impl Future<Output = Result<SweepSummary, SweepError>>,
    signal: impl Future<Output = ()>,
) -> Result<SweepSummary, SweepError> {
    tokio::pin!(collection);
    tokio::select! {
        biased;
        () = signal => {
            executor.cancel();
            match collection.await {
                Err(SweepError::Api(inventory_engine::limiter::ApiError::Cancelled)) | Ok(_) =>
                    Err(inventory_engine::limiter::ApiError::Cancelled.into()),
                Err(error) => Err(error),
            }
        }
        result = &mut collection => result,
    }
}

async fn sweep_id(
    store: &impl InventoryStore,
    config: &SweepConfig,
    account: &AccountId,
) -> Result<SweepId, SweepError> {
    if !config.resume {
        return SweepId::new(uuid::Uuid::new_v4().to_string()).map_err(SweepError::from);
    }
    let pending = store
        .discover_active_sweep_for(account)
        .await?
        .ok_or(SweepError::Operation("no pending sweep to resume"))?;
    store.resume_sweep(&pending, account).await?;
    Ok(pending)
}

fn validate_shared_transport(
    response_body_limit: usize,
    idle_timeout: Duration,
    idle_per_host: usize,
) -> Result<(), SweepError> {
    if !(1..=MAX_RESPONSE_BODY_LIMIT).contains(&response_body_limit) {
        return Err(SweepError::InvalidConfig(
            "response body limit must be in 1..=64 MiB",
        ));
    }
    if !IDLE_TIMEOUT_RANGE.contains(&idle_timeout) {
        return Err(SweepError::InvalidIdleTimeout {
            millis: idle_timeout.as_millis(),
            min_ms: IDLE_TIMEOUT_RANGE.start().as_millis(),
            max_ms: IDLE_TIMEOUT_RANGE.end().as_millis(),
        });
    }
    if idle_per_host == 0 {
        return Err(SweepError::InvalidPoolIdlePerHost {
            given: idle_per_host,
            min: 1,
        });
    }
    Ok(())
}
fn unique_purpose<'borrow, 'catalog>(
    catalog: &'borrow RuntimeCatalog<'catalog>,
    matches: impl Fn(&PlanPurpose) -> bool,
) -> Result<&'borrow CallablePlan<'catalog>, SweepError> {
    let mut plans = catalog
        .plans()
        .iter()
        .filter(|plan| matches(plan.purpose()));
    let plan = plans.next().ok_or(SweepError::Operation(
        "required reviewed bootstrap plan is missing",
    ))?;
    if plans.next().is_some() {
        return Err(SweepError::Operation("bootstrap purpose is ambiguous"));
    }
    Ok(plan)
}

fn parse_regions(
    rows: &[inventory_core::record::Record],
    path: &[inventory_core::record::FieldId],
) -> Result<Vec<Region>, SweepError> {
    // A repeated region name would seed its root work twice; keep the first occurrence.
    let mut seen = std::collections::BTreeSet::new();
    let mut regions = Vec::new();
    for row in rows {
        let value = record::path_value(row.root(), path)?
            .ok_or(SweepError::Operation("region row omitted its name"))?;
        let name = match value {
            inventory_core::record::ValueRef::Text(value) => value,
            _ => return Err(SweepError::Operation("region name is not text")),
        };
        let region = RegionId::parse(name)
            .map(Region::Regional)
            .map_err(|_| SweepError::Operation("region name is invalid"))?;
        if seen.insert(region.clone()) {
            regions.push(region);
        }
    }
    Ok(regions)
}
