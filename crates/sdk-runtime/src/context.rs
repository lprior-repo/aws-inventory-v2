use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_config::{
    BehaviorVersion, identity::IdentityCache, retry::RetryConfig, timeout::TimeoutConfig,
};
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_smithy_runtime_api::client::http::SharedHttpClient;
use aws_types::{SdkConfig, region::Region};
use inventory_core::record::MemberExclusions;
use inventory_engine::limiter::ApiError;
use tokio_util::sync::CancellationToken;

use crate::error::SdkServiceError;
use crate::stats::{SharedStatistics, Statistics};
use crate::transport::CappedHttpClient;

pub const DEFAULT_MAX_BODY_BYTES: usize = inventory_core::record::MAX_RECORD_BYTES;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ClientCacheKey {
    service: &'static str,
    client_type: TypeId,
    region: Arc<str>,
    endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ScopedConfigKey {
    region: Arc<str>,
    endpoint_url: Arc<str>,
    max_body_bytes: usize,
}

struct ClientFlightGuard {
    shared: Arc<Shared>,
    key: ClientCacheKey,
    signal: Arc<tokio::sync::watch::Sender<bool>>,
}

impl Drop for ClientFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut flights) = self.shared.sdk_client_flights.entries.lock()
            && matches!(
                flights.get(&self.key),
                Some(flight) if Arc::ptr_eq(flight, &self.signal)
            )
        {
            drop(flights.remove(&self.key));
        }
        self.signal.send_replace(true);
    }
}

enum ClientFlight<T> {
    Cached(T),
    Leader(ClientFlightGuard),
    Waiter(tokio::sync::watch::Receiver<bool>),
}

#[derive(Default)]
struct ClientFlightCache {
    entries: Mutex<HashMap<ClientCacheKey, Arc<tokio::sync::watch::Sender<bool>>>>,
}

pub struct ContextOptions {
    pub region: Region,
    pub endpoint_url: Option<String>,
    pub credentials_provider: SharedCredentialsProvider,
    pub credential_scope: String,
    pub timeout: Duration,
    pub max_body_bytes: usize,
    pub cancellation: CancellationToken,
    pub statistics: Option<StatisticsHandle>,
    pub http_client: Option<SharedHttpClient>,
}

#[derive(Clone, Default)]
pub struct StatisticsHandle(SharedStatistics);

impl StatisticsHandle {
    pub fn snapshot(&self) -> Statistics {
        self.0.snapshot()
    }

    pub fn register_successful_api_latency_services<'a>(
        &self,
        services: impl IntoIterator<Item = &'a str>,
    ) {
        self.0.latency().register_services(services);
    }

    pub fn successful_api_latency(&self) -> crate::ApiLatencySummary {
        self.0.latency().summary()
    }
}

struct Shared {
    base_http_client: SharedHttpClient,
    stats: SharedStatistics,
    credentials_provider: SharedCredentialsProvider,
    timeout: Duration,
    cancellation: CancellationToken,
    sdk_clients: Mutex<HashMap<ClientCacheKey, Box<dyn Any + Send + Sync>>>,
    sdk_client_flights: ClientFlightCache,
    scoped_configs: Mutex<Vec<(ScopedConfigKey, Arc<SdkConfig>)>>,
}

#[derive(Clone)]
pub struct Context {
    shared: Arc<Shared>,
    sdk_config: Arc<SdkConfig>,
    region: Region,
    base_endpoint_url: Option<Arc<str>>,
    scoped_endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
    exclusions: MemberExclusions,
}

impl Context {
    pub async fn new(options: ContextOptions, config: SdkConfig) -> Result<Self, ApiError> {
        validate_options(&options)?;
        Self::from_loaded_config(options, config)
    }

    fn from_loaded_config(options: ContextOptions, config: SdkConfig) -> Result<Self, ApiError> {
        let timeout_config = TimeoutConfig::builder()
            .operation_timeout(options.timeout)
            .build();
        let mut builder = config
            .to_builder()
            .behavior_version(BehaviorVersion::latest())
            .region(options.region.clone())
            .credentials_provider(options.credentials_provider.clone())
            // Use provider refresh timing directly; a second cache can mask rotated credentials.
            .identity_cache(IdentityCache::no_cache())
            .timeout_config(timeout_config);
        if let Some(endpoint_url) = options.endpoint_url.as_ref() {
            builder = builder.endpoint_url(endpoint_url.clone());
        }
        if let Some(http_client) = options.http_client.clone() {
            builder = builder.http_client(http_client);
        }
        let loaded_config = builder.build();
        let configured_endpoint = options
            .endpoint_url
            .or_else(|| loaded_config.endpoint_url().map(str::to_owned))
            .map(Arc::from);
        let base_http_client = loaded_config.http_client().ok_or_else(|| {
            ApiError::InvalidConfig("AWS SDK config did not provide an HTTP client".into())
        })?;
        let stats = match options.statistics {
            Some(statistics) => statistics.0,
            None => SharedStatistics::default(),
        };
        let sdk_config = configure_transport(
            &loaded_config,
            base_http_client.clone(),
            options.max_body_bytes,
            stats.clone(),
        );
        let shared = Arc::new(Shared {
            base_http_client,
            stats,
            credentials_provider: options.credentials_provider,
            timeout: options.timeout,
            cancellation: options.cancellation,
            sdk_clients: Mutex::new(HashMap::new()),
            sdk_client_flights: ClientFlightCache::default(),
            scoped_configs: Mutex::new(Vec::new()),
        });
        Ok(Self {
            shared,
            sdk_config: Arc::new(sdk_config),
            region: options.region,
            base_endpoint_url: configured_endpoint,
            scoped_endpoint_url: None,
            max_body_bytes: options.max_body_bytes,
            exclusions: MemberExclusions::default(),
        })
    }

    pub fn sdk_config(&self) -> &SdkConfig {
        &self.sdk_config
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub fn endpoint_url(&self) -> Option<&str> {
        self.scoped_endpoint_url
            .as_deref()
            .or(self.base_endpoint_url.as_deref())
    }

    pub fn timeout(&self) -> Duration {
        self.shared.timeout
    }

    pub fn max_body_bytes(&self) -> usize {
        self.max_body_bytes
    }

    pub fn cancellation(&self) -> &CancellationToken {
        &self.shared.cancellation
    }

    pub fn with_exclusions(&self, exclusions: MemberExclusions) -> Self {
        Self {
            exclusions,
            ..self.clone()
        }
    }

    pub fn exclusions(&self) -> MemberExclusions {
        self.exclusions
    }

    pub fn credentials_provider(&self) -> SharedCredentialsProvider {
        self.shared.credentials_provider.clone()
    }

    pub fn sdk_client<T>(
        &self,
        service: &'static str,
        http_body_limit: usize,
        build: impl FnOnce() -> T,
    ) -> Result<T, SdkServiceError>
    where
        T: Clone + Send + Sync + 'static,
    {
        if http_body_limit != self.max_body_bytes {
            return Err(SdkServiceError::internal(
                "SDK client body limit does not match its context",
            ));
        }
        let key = ClientCacheKey {
            service,
            client_type: TypeId::of::<T>(),
            region: Arc::from(self.region.as_ref()),
            endpoint_url: self.endpoint_url().map(Arc::from),
            max_body_bytes: http_body_limit,
        };
        let mut clients = self
            .shared
            .sdk_clients
            .lock()
            .map_err(|_| SdkServiceError::internal("SDK client cache is unavailable"))?;
        if let Some(client) = clients.get(&key) {
            return client
                .downcast_ref::<T>()
                .cloned()
                .ok_or_else(|| SdkServiceError::internal("SDK client cache type mismatch"));
        }
        let client = build();
        clients.insert(key, Box::new(client.clone()));
        Ok(client)
    }
    fn claim_discovery_flight<T>(
        &self,
        key: &ClientCacheKey,
    ) -> Result<ClientFlight<T>, SdkServiceError>
    where
        T: Clone + 'static,
    {
        let clients = self
            .shared
            .sdk_clients
            .lock()
            .map_err(|_| SdkServiceError::internal("SDK client cache is unavailable"))?;
        if let Some(client) = clients.get(key) {
            return client
                .downcast_ref::<T>()
                .cloned()
                .map(ClientFlight::Cached)
                .ok_or_else(|| SdkServiceError::internal("SDK client cache type mismatch"));
        }
        let mut flights = self
            .shared
            .sdk_client_flights
            .entries
            .lock()
            .map_err(|_| SdkServiceError::internal("SDK client cache is unavailable"))?;
        match flights.get(key) {
            Some(signal) => Ok(ClientFlight::Waiter(signal.subscribe())),
            None => {
                let (signal, receiver) = tokio::sync::watch::channel(false);
                drop(receiver);
                let signal = Arc::new(signal);
                flights.insert(key.clone(), signal.clone());
                Ok(ClientFlight::Leader(ClientFlightGuard {
                    shared: self.shared.clone(),
                    key: key.clone(),
                    signal,
                }))
            }
        }
    }

    fn cache_discovered_client<T>(
        &self,
        key: ClientCacheKey,
        client: T,
    ) -> Result<(T, bool), SdkServiceError>
    where
        T: Clone + Send + Sync + 'static,
    {
        let mut clients = self
            .shared
            .sdk_clients
            .lock()
            .map_err(|_| SdkServiceError::internal("SDK client cache is unavailable"))?;
        if let Some(cached) = clients.get(&key) {
            return cached
                .downcast_ref::<T>()
                .cloned()
                .map(|cached| (cached, false))
                .ok_or_else(|| SdkServiceError::internal("SDK client cache type mismatch"));
        }
        clients.insert(key, Box::new(client.clone()));
        Ok((client, true))
    }

    pub async fn sdk_client_with_reloader<T, Build, Fut, Reload>(
        &self,
        service: &'static str,
        http_body_limit: usize,
        build: Build,
    ) -> Result<T, SdkServiceError>
    where
        T: Clone + Send + Sync + 'static,
        Build: FnOnce() -> Fut,
        Fut: Future<Output = Result<(T, Reload), SdkServiceError>>,
        Reload: Future<Output = ()> + Send + 'static,
    {
        if http_body_limit != self.max_body_bytes {
            return Err(SdkServiceError::internal(
                "SDK client body limit does not match its context",
            ));
        }
        if self.endpoint_url().is_some() {
            return Err(SdkServiceError::internal(
                "endpoint discovery cannot be enabled with an endpoint override",
            ));
        }
        let key = ClientCacheKey {
            service,
            client_type: TypeId::of::<T>(),
            region: Arc::from(self.region.as_ref()),
            endpoint_url: None,
            max_body_bytes: http_body_limit,
        };
        let mut build = Some(build);
        loop {
            match self.claim_discovery_flight::<T>(&key)? {
                ClientFlight::Cached(client) => return Ok(client),
                ClientFlight::Waiter(mut ready) => ready
                    .changed()
                    .await
                    .map_err(|_| SdkServiceError::internal("SDK client cache flight closed"))?,
                ClientFlight::Leader(guard) => {
                    let build = build.take().ok_or_else(|| {
                        SdkServiceError::internal("SDK client cache flight lost its builder")
                    })?;
                    let (client, reloader) = self.await_sdk(build()).await?;
                    let (client, inserted) = self.cache_discovered_client(key.clone(), client)?;
                    drop(guard);
                    if inserted {
                        tokio::spawn(reloader);
                    }
                    return Ok(client);
                }
            }
        }
    }

    pub fn with_scope(&self, region: Region, endpoint_url: Option<String>) -> Self {
        let sdk_config = self.sdk_config.to_builder().region(region.clone()).build();
        Self {
            shared: self.shared.clone(),
            sdk_config: Arc::new(sdk_config),
            region,
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: endpoint_url.map(Arc::from),
            max_body_bytes: self.max_body_bytes,
            exclusions: self.exclusions,
        }
    }

    /// Reuses regional SDK transport configuration for identical sweep call scopes.
    pub fn with_call_scope(
        &self,
        region: Region,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
    ) -> Result<Self, ApiError> {
        if max_body_bytes == 0 {
            return Err(ApiError::InvalidConfig(
                "maximum SDK response body must be non-zero".into(),
            ));
        }
        let (sdk_config, scoped_endpoint_url) =
            self.scoped_config(&region, endpoint_url, max_body_bytes)?;
        Ok(Self {
            shared: self.shared.clone(),
            sdk_config,
            region,
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: Some(scoped_endpoint_url),
            max_body_bytes,
            exclusions,
        })
    }

    fn scoped_config(
        &self,
        region: &Region,
        endpoint_url: &str,
        max_body_bytes: usize,
    ) -> Result<(Arc<SdkConfig>, Arc<str>), ApiError> {
        let mut configs = self
            .shared
            .scoped_configs
            .lock()
            .map_err(|_| ApiError::Permanent("SDK context cache poisoned".into()))?;
        let requested = (region.as_ref(), endpoint_url, max_body_bytes);
        match configs.binary_search_by(|(key, _)| {
            (
                key.region.as_ref(),
                key.endpoint_url.as_ref(),
                key.max_body_bytes,
            )
                .cmp(&requested)
        }) {
            Ok(index) => {
                let (key, config) = configs.get(index).ok_or_else(|| {
                    ApiError::Permanent("SDK scope cache index out of range".into())
                })?;
                Ok((Arc::clone(config), Arc::clone(&key.endpoint_url)))
            }
            Err(index) => {
                configs.try_reserve(1).map_err(|_| {
                    ApiError::Exhausted("SDK context cache allocation failed".into())
                })?;
                let regional = self
                    .sdk_config
                    .to_builder()
                    .region(region.clone())
                    .use_fips(false)
                    .use_dual_stack(false)
                    .build();
                let configured = Arc::new(configure_transport(
                    &regional,
                    self.shared.base_http_client.clone(),
                    max_body_bytes,
                    self.shared.stats.clone(),
                ));
                let scoped_endpoint_url: Arc<str> = Arc::from(endpoint_url);
                configs.insert(
                    index,
                    (
                        ScopedConfigKey {
                            region: Arc::from(region.as_ref()),
                            endpoint_url: Arc::clone(&scoped_endpoint_url),
                            max_body_bytes,
                        },
                        Arc::clone(&configured),
                    ),
                );
                Ok((configured, scoped_endpoint_url))
            }
        }
    }

    pub fn with_max_body_bytes(&self, max_body_bytes: usize) -> Result<Self, ApiError> {
        if max_body_bytes == 0 {
            return Err(ApiError::InvalidConfig(
                "maximum SDK response body must be non-zero".into(),
            ));
        }
        let sdk_config = configure_transport(
            &self.sdk_config,
            self.shared.base_http_client.clone(),
            max_body_bytes,
            self.shared.stats.clone(),
        );
        Ok(Self {
            shared: self.shared.clone(),
            sdk_config: Arc::new(sdk_config),
            region: self.region.clone(),
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: self.scoped_endpoint_url.clone(),
            max_body_bytes,
            exclusions: self.exclusions,
        })
    }

    pub fn statistics(&self) -> Statistics {
        self.shared.stats.snapshot()
    }

    pub fn register_successful_api_latency_services<'a>(
        &self,
        services: impl IntoIterator<Item = &'a str>,
    ) {
        self.shared.stats.latency().register_services(services);
    }

    pub fn record_successful_api_latency(&self, service: &str, elapsed: Duration) {
        self.shared.stats.latency().record(service, elapsed);
    }

    pub fn successful_api_latency(&self) -> crate::ApiLatencySummary {
        self.shared.stats.latency().summary()
    }

    pub async fn await_sdk<T, F>(&self, operation: F) -> Result<T, SdkServiceError>
    where
        F: Future<Output = Result<T, SdkServiceError>>,
    {
        tokio::select! {
            _ = self.shared.cancellation.cancelled() => {
                Err(SdkServiceError::from_api_error(ApiError::Cancelled))
            }
            result = tokio::time::timeout(self.shared.timeout, Box::pin(operation)) => {
                match result {
                    Ok(outcome) => outcome,
                    Err(_) => Err(SdkServiceError::from_api_error(ApiError::Timeout)),
                }
            }
        }
    }
}

fn validate_options(options: &ContextOptions) -> Result<(), ApiError> {
    if options.timeout.is_zero() {
        return Err(ApiError::InvalidConfig(
            "SDK timeout must be non-zero".into(),
        ));
    }
    if options.max_body_bytes == 0 {
        return Err(ApiError::InvalidConfig(
            "maximum SDK response body must be non-zero".into(),
        ));
    }
    Ok(())
}

fn configure_transport(
    config: &SdkConfig,
    base_http_client: SharedHttpClient,
    max_body_bytes: usize,
    stats: SharedStatistics,
) -> SdkConfig {
    let capped_client = SharedHttpClient::new(CappedHttpClient::new(
        base_http_client,
        max_body_bytes,
        stats,
    ));
    config
        .to_builder()
        .retry_config(RetryConfig::disabled())
        .http_client(capped_client)
        .build()
}

#[cfg(test)]
mod tests;
