pub(crate) mod availability;
pub(crate) mod bootstrap;
use bootstrap::{bootstrap_account, discover_regions};
mod collection;
mod descriptors;
#[path = "execution/draining.rs"]
mod draining;
use draining::*;
mod slice;
use slice::SliceBudget;
pub(crate) mod discovery;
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
    inventory::{InventoryStore, ProjectionStore, SweepId, WorkSpec},
    limiter::{ApiExecutor, ExecutorConfig},
};
use inventory_sdk_runtime::{
    Context, ContextOptions, DEFAULT_MAX_CONNECTIONS, HttpClientOptions, IDLE_TIMEOUT_RANGE,
    SharedHttpClient, Statistics, StatisticsHandle, shared_http_client,
};

use super::{ScopeOutcomes, SweepConfig, SweepError, SweepSummary, call, input, record};

const LEASE_MARGIN_MS: u64 = 30_000;
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(90);
const DEFAULT_POOL_IDLE_PER_HOST: usize = 16;
const DEFAULT_RESPONSE_BODY_LIMIT: usize = 8_388_608;
const MAX_RESPONSE_BODY_LIMIT: usize = 64 * 1_048_576;
/// Validate the field registry and generated SDK coverage before creating clients.
pub fn validate_sdk_catalog(catalog: &RuntimeCatalog<'_>) -> Result<(), SweepError> {
    validate_sdk_plans(catalog, catalog.plans())
}

pub(crate) fn validate_sdk_plans<'plan, 'catalog>(
    catalog: &RuntimeCatalog<'catalog>,
    plans: impl IntoIterator<Item = &'plan CallablePlan<'catalog>>,
) -> Result<(), SweepError>
where
    'catalog: 'plan,
{
    validate_field_registry(catalog)?;
    for plan in plans {
        validate_sdk_operation(plan)?;
    }
    Ok(())
}

pub(crate) fn validate_sdk_plan(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
) -> Result<(), SweepError> {
    validate_field_registry(catalog)?;
    validate_sdk_operation(plan)
}

fn validate_field_registry(catalog: &RuntimeCatalog<'_>) -> Result<(), SweepError> {
    if catalog.catalog().field_registry_digest() != inventory_sdk_services::FIELD_REGISTRY_DIGEST {
        return Err(SweepError::InvalidConfig(
            "runtime catalog and generated AWS SDK field registries do not match",
        ));
    }
    Ok(())
}

fn validate_sdk_operation(plan: &CallablePlan<'_>) -> Result<(), SweepError> {
    if !inventory_sdk_services::supports(plan.service_name(), plan.operation_name()) {
        return Err(SweepError::InvalidConfig(
            "runtime catalog operation has no generated AWS SDK client",
        ));
    }
    Ok(())
}

pub(super) struct BootstrapContext<'a, 'catalog, C: CredentialSource> {
    pub catalog: &'a RuntimeCatalog<'catalog>,
    pub client: &'a Context,
    pub executor: &'a ApiExecutor,
    pub home: &'a RegionId,
    pub config: &'a SweepConfig,
    pub metrics: &'a crate::metrics::Accumulators,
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
    run_collection(catalog, store, config, credentials, control, async {
        // The outbox is global, not account-local. Only the durable path
        // supplies this query; fleet takes its own snapshot after its accounts settle.
        Ok(store.projection_state().await?.pending)
    })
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
    run_collection(
        catalog,
        store,
        config,
        credentials,
        control,
        std::future::ready(Ok(0)),
    )
    .await
}

async fn run_collection<S: InventoryStore>(
    catalog: &RuntimeCatalog<'_>,
    store: &S,
    config: SweepConfig,
    credentials: &impl CredentialSource,
    control: crate::SweepControl,
    graph_pending: impl Future<Output = Result<u64, inventory_engine::inventory::StoreError>> + Send,
) -> Result<SweepSummary, SweepError> {
    validate_sdk_catalog(catalog)?;
    let mut runtime =
        collection::Resources::new(&config, credentials, control.cancel.clone()).await?;
    runtime.executor = runtime.executor.with_cancellation_parent(&control.cancel);
    runtime.set_shutdown_grace(control.shutdown_grace);
    runtime.set_attempts(control.attempts);
    let progress = crate::control::Progress::new(control.progress);
    // One allocation per sweep keeps the collection frame out of every CLI and
    // service future that supervises it; page jobs are still bounded separately.
    let collection = Box::pin(collection::collect(
        catalog,
        store,
        &config,
        credentials,
        &runtime,
        &progress,
        graph_pending,
    ));
    let mut summary = supervise(&runtime.executor, collection, control.cancel.cancelled()).await?;
    summary.aws_limits = runtime.executor.bucket_limits();
    Ok(progress.finish(summary))
}

/// Resolve the account identity behind `credentials` without touching the store.
pub async fn resolve_account(
    catalog: &RuntimeCatalog<'_>,
    config: &SweepConfig,
    credentials: &impl CredentialSource,
) -> Result<AccountId, SweepError> {
    validate_sdk_catalog(catalog)?;
    let runtime = collection::Resources::new(
        config,
        credentials,
        tokio_util::sync::CancellationToken::new(),
    )
    .await?;
    bootstrap_account(&runtime.bootstrap(catalog, config, credentials)).await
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
    limit: Option<descriptors::SoftLimit>,
) -> Result<HttpClientOptions, SweepError> {
    let max_connections = connection_limit(limit);
    let (idle_timeout, max_idle_per_host) = pool_settings(config)?;
    http_client_options(
        idle_timeout,
        max_idle_per_host,
        max_connections,
        config.ca_bundle.as_deref(),
    )
    .await
}

pub(super) async fn http_client_options(
    idle_timeout: Duration,
    max_idle_per_host: usize,
    max_connections: usize,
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
        max_connections,
        connect_timeout: inventory_sdk_runtime::DEFAULT_CONNECT_TIMEOUT,
        native_roots: true,
        extra_ca_pem,
    })
}

fn connection_limit(limit: Option<descriptors::SoftLimit>) -> usize {
    let current = raise_nofile_soft_limit(limit);
    match current {
        None | Some(descriptors::SoftLimit::Unlimited) => DEFAULT_MAX_CONNECTIONS,
        Some(descriptors::SoftLimit::Files(files)) => {
            let available = files.saturating_sub(256);
            match usize::try_from(available) {
                Ok(count) => count.clamp(1, DEFAULT_MAX_CONNECTIONS),
                Err(_) => DEFAULT_MAX_CONNECTIONS,
            }
        }
    }
}

fn raise_nofile_soft_limit(
    configured: Option<descriptors::SoftLimit>,
) -> Option<descriptors::SoftLimit> {
    raise_nofile_soft_limit_unix(configured)
}

#[cfg(unix)]
fn raise_nofile_soft_limit_unix(
    configured: Option<descriptors::SoftLimit>,
) -> Option<descriptors::SoftLimit> {
    use nix::sys::resource::{Resource, getrlimit, setrlimit};

    let (soft, hard) = match getrlimit(Resource::RLIMIT_NOFILE) {
        Ok(limits) => limits,
        Err(error) => {
            tracing::warn!(%error, "could not read NOFILE limits");
            return configured;
        }
    };
    let after = if soft < hard {
        match setrlimit(Resource::RLIMIT_NOFILE, hard, hard) {
            Ok(()) => hard,
            Err(error) => {
                tracing::warn!(%error, soft, hard, "could not raise soft NOFILE limit");
                soft
            }
        }
    } else {
        soft
    };
    tracing::info!(before = soft, hard, after, "NOFILE limits");
    match configured {
        Some(descriptors::SoftLimit::Files(files)) if files != soft => {
            Some(descriptors::SoftLimit::Files(files))
        }
        Some(descriptors::SoftLimit::Unlimited) if soft < hard => {
            Some(descriptors::SoftLimit::Unlimited)
        }
        _ => Some(descriptors::SoftLimit::Files(after)),
    }
}

#[cfg(not(unix))]
fn raise_nofile_soft_limit_unix(
    configured: Option<descriptors::SoftLimit>,
) -> Option<descriptors::SoftLimit> {
    configured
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
    rows.iter()
        .map(|row| {
            let value = record::path_value(row.root(), path)?
                .ok_or(SweepError::Operation("region row omitted its name"))?;
            let name = match value {
                inventory_core::record::ValueRef::Text(value) => value,
                _ => return Err(SweepError::Operation("region name is not text")),
            };
            RegionId::parse(name)
                .map(Region::Regional)
                .map_err(|_| SweepError::Operation("region name is invalid"))
        })
        .collect()
}
