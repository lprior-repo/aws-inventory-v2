use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
mod client;
mod send;
use client::{Claim, ClientCell};
pub use send::WireResponse;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use aws_config::{
    BehaviorVersion, identity::IdentityCache, retry::RetryConfig, timeout::TimeoutConfig,
};
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_smithy_runtime_api::client::http::{SharedHttpClient, SharedHttpConnector};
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
    region: Arc<Region>,
    endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
}
type RegionalConfigs = HashMap<usize, Arc<OnceLock<Regional>>>;

struct Regional {
    region: Arc<Region>,
    config: Arc<SdkConfig>,
    connector: SharedHttpConnector,
}

#[derive(Default)]
struct ScopedConfigCache {
    regions: HashMap<String, RegionalConfigs>,
    endpoints: HashSet<Arc<str>>,
}

struct CallScope {
    config: Arc<SdkConfig>,
    region: Arc<Region>,
    endpoint: Arc<str>,
    connector: SharedHttpConnector,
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
    sdk_clients: Mutex<HashMap<ClientCacheKey, Arc<ClientCell>>>,
    scoped_configs: Mutex<ScopedConfigCache>,
}

#[derive(Clone)]
pub struct Context {
    shared: Arc<Shared>,
    sdk_config: Arc<SdkConfig>,
    connector: SharedHttpConnector,
    region: Arc<Region>,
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
        let connector = send::connector(&sdk_config)?;
        let shared = Arc::new(Shared {
            base_http_client,
            stats,
            credentials_provider: options.credentials_provider,
            timeout: options.timeout,
            cancellation: options.cancellation,
            sdk_clients: Mutex::new(HashMap::new()),
            scoped_configs: Mutex::default(),
        });
        Ok(Self {
            shared,
            sdk_config: Arc::new(sdk_config),
            connector,
            region: Arc::new(options.region),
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

    fn endpoint_url_arc(&self) -> Option<Arc<str>> {
        self.scoped_endpoint_url
            .as_ref()
            .or(self.base_endpoint_url.as_ref())
            .map(Arc::clone)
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
            region: Arc::clone(&self.region),
            endpoint_url: self.endpoint_url_arc(),
            max_body_bytes: http_body_limit,
        };
        let cell = self.client_cell(key)?;
        match cell.claim(false)? {
            Claim::Cached(client) => Ok(client),
            Claim::Leader(guard) => guard.publish(build()),
            Claim::Waiter(_) => Err(SdkServiceError::internal(
                "unexpected asynchronous client waiter",
            )),
        }
    }

    fn client_cell(&self, key: ClientCacheKey) -> Result<Arc<ClientCell>, SdkServiceError> {
        let mut clients = self
            .shared
            .sdk_clients
            .lock()
            .map_err(|_| SdkServiceError::internal("SDK client cache is unavailable"))?;
        Ok(Arc::clone(clients.entry(key).or_default()))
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
            region: Arc::clone(&self.region),
            endpoint_url: None,
            max_body_bytes: http_body_limit,
        };
        let cell = self.client_cell(key)?;
        loop {
            match cell.claim(true)? {
                Claim::Cached(client) => return Ok(client),
                Claim::Waiter(mut ready) => tokio::select! {
                    () = self.cancellation().cancelled() => return Err(SdkServiceError::from_api_error(ApiError::Cancelled)),
                    result = ready.changed() => result.map_err(|_| SdkServiceError::internal("SDK client cache flight closed"))?,
                },
                Claim::Leader(guard) => {
                    let (client, reloader) = self.await_sdk(build()).await?;
                    let client = guard.publish(client)?;
                    tokio::spawn(reloader);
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
            connector: self.connector.clone(),
            region: Arc::new(region),
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: endpoint_url.map(Arc::from),
            max_body_bytes: self.max_body_bytes,
            exclusions: self.exclusions,
        }
    }

    /// Reuses regional SDK transport configuration for identical sweep call scopes.
    pub fn with_call_scope(
        &self,
        region: impl AsRef<str>,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
    ) -> Result<Self, ApiError> {
        if max_body_bytes == 0 {
            return Err(ApiError::InvalidConfig(
                "maximum SDK response body must be non-zero".into(),
            ));
        }
        let scope = self.scoped_config(region.as_ref(), endpoint_url, max_body_bytes)?;
        Ok(Self {
            shared: self.shared.clone(),
            sdk_config: scope.config,
            connector: scope.connector,
            region: scope.region,
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: Some(scope.endpoint),
            max_body_bytes,
            exclusions,
        })
    }

    fn scoped_config(
        &self,
        region: &str,
        endpoint_url: &str,
        max_body_bytes: usize,
    ) -> Result<CallScope, ApiError> {
        // Endpoint overrides are applied by the service builder. Only region
        // and body limit change the transport held by the SDK config.
        let (endpoint, cell) = {
            let mut configs = self
                .shared
                .scoped_configs
                .lock()
                .map_err(|_| ApiError::Permanent("SDK context cache poisoned".into()))?;
            let endpoint = match configs.endpoints.get(endpoint_url) {
                Some(url) => Arc::clone(url),
                None => {
                    let url = Arc::<str>::from(endpoint_url);
                    configs.endpoints.insert(Arc::clone(&url));
                    url
                }
            };
            let limits = match configs.regions.get_mut(region) {
                Some(limits) => limits,
                None => configs.regions.entry(region.to_owned()).or_default(),
            };
            (
                endpoint,
                Arc::clone(limits.entry(max_body_bytes).or_default()),
            )
        };
        if let Some(configured) = cell.get() {
            return Ok(CallScope::new(configured, endpoint));
        }
        let region = Region::new(region.to_owned());
        let regional = self
            .sdk_config
            .to_builder()
            .region(region.clone())
            .use_fips(false)
            .use_dual_stack(false)
            .build();
        let config = configure_transport(
            &regional,
            self.shared.base_http_client.clone(),
            max_body_bytes,
            self.shared.stats.clone(),
        );
        let connector = send::connector(&config)?;
        let configured = cell.get_or_init(|| Regional {
            region: Arc::new(region),
            config: Arc::new(config),
            connector,
        });
        Ok(CallScope::new(configured, endpoint))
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
        let connector = send::connector(&sdk_config)?;
        Ok(Self {
            shared: self.shared.clone(),
            sdk_config: Arc::new(sdk_config),
            connector,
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

impl CallScope {
    fn new(configured: &Regional, endpoint: Arc<str>) -> Self {
        Self {
            config: Arc::clone(&configured.config),
            region: Arc::clone(&configured.region),
            endpoint,
            connector: configured.connector.clone(),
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
