use std::collections::{HashMap, HashSet};
mod clock;
mod send;
pub use clock::ClockOffset;
use clock::ServerClock;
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

const MAX_SCOPED_REGIONS: usize = 256;
const MAX_BODY_LIMITS_PER_REGION: usize = 64;
const MAX_SCOPED_ENDPOINTS: usize = 16_384;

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

impl ScopedConfigCache {
    fn cell(&mut self, region: &str, max_body_bytes: usize) -> Arc<OnceLock<Regional>> {
        if let Some(limits) = self.regions.get_mut(region) {
            if limits.len() < MAX_BODY_LIMITS_PER_REGION || limits.contains_key(&max_body_bytes) {
                return Arc::clone(limits.entry(max_body_bytes).or_default());
            }
            return Arc::new(OnceLock::new());
        }
        if self.regions.len() < MAX_SCOPED_REGIONS {
            return Arc::clone(
                self.regions
                    .entry(region.to_owned())
                    .or_default()
                    .entry(max_body_bytes)
                    .or_default(),
            );
        }
        Arc::new(OnceLock::new())
    }

    fn endpoint(&mut self, endpoint_url: &str) -> Arc<str> {
        if let Some(url) = self.endpoints.get(endpoint_url) {
            return Arc::clone(url);
        }
        let url = Arc::<str>::from(endpoint_url);
        if self.endpoints.len() < MAX_SCOPED_ENDPOINTS {
            self.endpoints.insert(Arc::clone(&url));
        }
        url
    }
}

struct CallScope {
    config: Arc<SdkConfig>,
    region: Arc<Region>,
    endpoint: Arc<str>,
    connector: SharedHttpConnector,
    credentials_provider: SharedCredentialsProvider,
}

#[derive(Clone)]
pub struct RegionalCallScope {
    pub region: String,
    pub endpoint_url: String,
    pub credentials_provider: SharedCredentialsProvider,
}

pub struct ContextOptions {
    pub region: Region,
    pub endpoint_url: Option<String>,
    pub credentials_provider: SharedCredentialsProvider,
    pub regional_call_scopes: Vec<RegionalCallScope>,
    pub timeout: Duration,
    pub max_body_bytes: usize,
    pub cancellation: CancellationToken,
    pub statistics: Option<StatisticsHandle>,
    pub http_client: Option<SharedHttpClient>,
}

#[derive(Clone, Default)]
pub struct StatisticsHandle(SharedStatistics);

impl StatisticsHandle {
    #[must_use]
    pub fn snapshot(&self) -> Statistics {
        self.0.snapshot()
    }

    pub fn register_successful_api_latency_services<'a>(
        &self,
        services: impl IntoIterator<Item = &'a str>,
    ) {
        self.0.latency().register_services(services);
    }

    #[must_use]
    pub fn successful_api_latency(&self) -> crate::ApiLatencySummary {
        self.0.latency().summary()
    }
}

struct Shared {
    base_http_client: SharedHttpClient,
    stats: SharedStatistics,
    regional_call_scopes: HashMap<String, RegionalCallScope>,
    timeout: Duration,
    cancellation: CancellationToken,
    scoped_configs: Mutex<ScopedConfigCache>,
    clock: ServerClock,
}

#[derive(Clone)]
pub struct Context {
    shared: Arc<Shared>,
    credentials_provider: SharedCredentialsProvider,
    sdk_config: Arc<SdkConfig>,
    connector: SharedHttpConnector,
    region: Arc<Region>,
    base_endpoint_url: Option<Arc<str>>,
    scoped_endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
    exclusions: MemberExclusions,
    metric_scope: Option<Arc<crate::stats::TransportMetricScope>>,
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
        let mut regional_call_scopes = HashMap::new();
        regional_call_scopes
            .try_reserve(options.regional_call_scopes.len())
            .map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
        for scope in options.regional_call_scopes {
            regional_call_scopes.insert(scope.region.clone(), scope);
        }
        let shared = Arc::new(Shared {
            base_http_client,
            stats,
            regional_call_scopes,
            timeout: options.timeout,
            cancellation: options.cancellation,
            scoped_configs: Mutex::default(),
            clock: ServerClock::default(),
        });
        Ok(Self {
            credentials_provider: options.credentials_provider,
            shared,
            sdk_config: Arc::new(sdk_config),
            connector,
            region: Arc::new(options.region),
            base_endpoint_url: configured_endpoint,
            scoped_endpoint_url: None,
            max_body_bytes: options.max_body_bytes,
            exclusions: MemberExclusions::default(),
            metric_scope: None,
        })
    }

    #[must_use]
    pub fn sdk_config(&self) -> &SdkConfig {
        &self.sdk_config
    }

    #[must_use]
    pub fn region(&self) -> &Region {
        &self.region
    }

    #[must_use]
    pub fn endpoint_url(&self) -> Option<&str> {
        self.scoped_endpoint_url
            .as_deref()
            .or(self.base_endpoint_url.as_deref())
    }

    #[must_use]
    pub fn timeout(&self) -> Duration {
        self.shared.timeout
    }

    #[must_use]
    pub const fn max_body_bytes(&self) -> usize {
        self.max_body_bytes
    }

    #[must_use]
    pub fn cancellation(&self) -> &CancellationToken {
        &self.shared.cancellation
    }

    #[must_use]
    pub fn signing_clock(&self) -> ClockOffset {
        self.shared.clock.offset()
    }

    #[must_use]
    pub fn with_exclusions(&self, exclusions: MemberExclusions) -> Self {
        Self {
            exclusions,
            ..self.clone()
        }
    }

    #[must_use]
    pub const fn exclusions(&self) -> MemberExclusions {
        self.exclusions
    }

    #[must_use]
    pub fn credentials_provider(&self) -> SharedCredentialsProvider {
        self.credentials_provider.clone()
    }

    #[must_use]
    pub fn signing_region(&self) -> &Region {
        &self.region
    }

    pub fn with_call_scope(
        &self,
        region: impl AsRef<str>,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
    ) -> Result<Self, ApiError> {
        let region_ref = region.as_ref();
        let regional = self.shared.regional_call_scopes.get(region_ref);
        if self.requires_regional_scope() && regional.is_none() {
            return Err(ApiError::InvalidConfig(
                "no regional SDK context for signing region".into(),
            ));
        }
        let regional_endpoint = regional.map_or(endpoint_url, |scope| scope.endpoint_url.as_str());
        self.with_call_scope_credentials(
            region_ref,
            regional_endpoint,
            exclusions,
            max_body_bytes,
            None,
        )
    }

    pub fn selected_credentials_provider(
        &self,
        region: &str,
    ) -> Result<SharedCredentialsProvider, ApiError> {
        if self.shared.regional_call_scopes.is_empty() {
            return Ok(self.credentials_provider.clone());
        }
        self.shared
            .regional_call_scopes
            .get(region)
            .map(|scope| scope.credentials_provider.clone())
            .ok_or_else(|| {
                ApiError::InvalidConfig("no regional SDK credentials for signing region".into())
            })
    }

    #[must_use]
    pub fn regional_endpoint(&self, region: &str) -> Option<&str> {
        self.shared
            .regional_call_scopes
            .get(region)
            .map(|scope| scope.endpoint_url.as_str())
    }

    #[must_use]
    pub fn requires_regional_scope(&self) -> bool {
        !self.shared.regional_call_scopes.is_empty()
    }

    #[must_use]
    pub fn for_signing_region(&self, region: &str) -> Option<&RegionalCallScope> {
        self.shared.regional_call_scopes.get(region)
    }

    pub fn with_required_call_scope(
        &self,
        region: impl AsRef<str>,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
    ) -> Result<Self, ApiError> {
        let region_ref = region.as_ref();
        let scope = self
            .shared
            .regional_call_scopes
            .get(region_ref)
            .ok_or_else(|| {
                ApiError::InvalidConfig("no regional SDK context for signing region".into())
            })?;
        if scope.endpoint_url != endpoint_url {
            return Err(ApiError::InvalidConfig(
                "regional SDK endpoint does not match signing region".into(),
            ));
        }
        self.with_call_scope_credentials(
            region_ref,
            &scope.endpoint_url,
            exclusions,
            max_body_bytes,
            None,
        )
    }

    pub fn with_call_scope_and_credentials(
        &self,
        region: impl AsRef<str>,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
        credentials_provider: SharedCredentialsProvider,
    ) -> Result<Self, ApiError> {
        let region_ref = region.as_ref();
        if self.requires_regional_scope()
            && self.regional_endpoint(region_ref) != Some(endpoint_url)
        {
            return Err(ApiError::InvalidConfig(
                "regional SDK endpoint does not match signing region".into(),
            ));
        }
        self.with_call_scope_credentials(
            region_ref,
            endpoint_url,
            exclusions,
            max_body_bytes,
            Some(credentials_provider),
        )
    }

    fn with_call_scope_credentials(
        &self,
        region: &str,
        endpoint_url: &str,
        exclusions: MemberExclusions,
        max_body_bytes: usize,
        credentials_provider: Option<SharedCredentialsProvider>,
    ) -> Result<Self, ApiError> {
        if max_body_bytes == 0 {
            return Err(ApiError::InvalidConfig(
                "maximum SDK response body must be non-zero".into(),
            ));
        }
        let scope =
            self.scoped_config(region, endpoint_url, max_body_bytes, credentials_provider)?;
        Ok(Self {
            shared: Arc::clone(&self.shared),
            credentials_provider: scope.credentials_provider,
            sdk_config: scope.config,
            connector: scope.connector,
            region: scope.region,
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: Some(scope.endpoint),
            max_body_bytes,
            exclusions,
            metric_scope: self.metric_scope.clone(),
        })
    }

    #[must_use]
    pub fn with_timing_scope(&self, service: &str, region: &str) -> Self {
        let metric_scope = self.shared.stats.metric_scope(service, region);
        Self {
            metric_scope: Some(metric_scope),
            ..self.clone()
        }
    }

    fn scoped_config(
        &self,
        region: &str,
        endpoint_url: &str,
        max_body_bytes: usize,
        credentials_provider: Option<SharedCredentialsProvider>,
    ) -> Result<CallScope, ApiError> {
        if let Some(provider) = credentials_provider {
            return self.scoped_config_with_credentials(
                region,
                endpoint_url,
                max_body_bytes,
                provider,
            );
        }
        let scope_credentials = if self.shared.regional_call_scopes.is_empty() {
            self.credentials_provider.clone()
        } else {
            let provider = self.selected_credentials_provider(region)?;
            return self.scoped_config_with_credentials(
                region,
                endpoint_url,
                max_body_bytes,
                provider,
            );
        };
        let (endpoint, cell) = {
            let mut configs = self
                .shared
                .scoped_configs
                .lock()
                .map_err(|_| ApiError::Permanent("SDK context cache poisoned".into()))?;
            (
                configs.endpoint(endpoint_url),
                configs.cell(region, max_body_bytes),
            )
        };
        if let Some(configured) = cell.get() {
            return Ok(CallScope::new(configured, endpoint, scope_credentials));
        }
        let owned_region = Region::new(region.to_owned());
        let regional = self
            .sdk_config
            .to_builder()
            .region(owned_region.clone())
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
            region: Arc::new(owned_region),
            config: Arc::new(config),
            connector,
        });
        Ok(CallScope::new(configured, endpoint, scope_credentials))
    }

    fn scoped_config_with_credentials(
        &self,
        region: &str,
        endpoint_url: &str,
        max_body_bytes: usize,
        credentials_provider: SharedCredentialsProvider,
    ) -> Result<CallScope, ApiError> {
        let endpoint = Arc::<str>::from(endpoint_url);
        let owned_region = Region::new(region.to_owned());
        let config = self
            .sdk_config
            .to_builder()
            .region(owned_region.clone())
            .credentials_provider(credentials_provider.clone())
            .use_fips(false)
            .use_dual_stack(false)
            .build();
        let inner_config = configure_transport(
            &config,
            self.shared.base_http_client.clone(),
            max_body_bytes,
            self.shared.stats.clone(),
        );
        let connector = send::connector(&inner_config)?;
        let configured = Regional {
            region: Arc::new(owned_region),
            config: Arc::new(inner_config),
            connector,
        };
        Ok(CallScope::new(&configured, endpoint, credentials_provider))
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
            shared: Arc::clone(&self.shared),
            credentials_provider: self.credentials_provider.clone(),
            sdk_config: Arc::new(sdk_config),
            connector,
            region: Arc::clone(&self.region),
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: self.scoped_endpoint_url.clone(),
            max_body_bytes,
            exclusions: self.exclusions,
            metric_scope: self.metric_scope.clone(),
        })
    }

    #[must_use]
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

    #[must_use]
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
            result = tokio::time::timeout(self.shared.timeout, operation) => {
                match result {
                    Ok(outcome) => outcome,
                    Err(_) => Err(SdkServiceError::from_api_error(ApiError::Timeout)),
                }
            }
        }
    }
}

impl CallScope {
    fn new(
        configured: &Regional,
        endpoint: Arc<str>,
        credentials_provider: SharedCredentialsProvider,
    ) -> Self {
        Self {
            config: Arc::clone(&configured.config),
            region: Arc::clone(&configured.region),
            endpoint,
            connector: configured.connector.clone(),
            credentials_provider,
        }
    }
}

fn validate_options(options: &ContextOptions) -> Result<(), ApiError> {
    if options.regional_call_scopes.len() > 256 {
        return Err(ApiError::InvalidConfig(
            "regional SDK call scopes exceed 256 regions".into(),
        ));
    }
    let mut regions = HashSet::new();
    for scope in &options.regional_call_scopes {
        if scope.region.is_empty()
            || !regions.insert(scope.region.as_str())
            || scope.endpoint_url.parse::<http::Uri>().is_err()
        {
            return Err(ApiError::InvalidConfig(
                "regional SDK call scope is invalid or duplicated".into(),
            ));
        }
    }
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
