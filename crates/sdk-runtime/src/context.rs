use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
mod client;
use client::{Claim, ClientCell};
use std::sync::{Arc, Mutex, OnceLock};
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
    region: Arc<Region>,
    endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
}
type RegionalConfigs = HashMap<usize, Arc<OnceLock<Regional>>>;

struct Regional {
    region: Arc<Region>,
    config: Arc<SdkConfig>,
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
        let configured = cell.get_or_init(|| {
            let region = Region::new(region.to_owned());
            let regional = self
                .sdk_config
                .to_builder()
                .region(region.clone())
                .use_fips(false)
                .use_dual_stack(false)
                .build();
            Regional {
                region: Arc::new(region),
                config: Arc::new(configure_transport(
                    &regional,
                    self.shared.base_http_client.clone(),
                    max_body_bytes,
                    self.shared.stats.clone(),
                )),
            }
        });
        Ok(CallScope {
            config: Arc::clone(&configured.config),
            region: Arc::clone(&configured.region),
            endpoint,
        })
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
mod tests {
    use std::error::Error;
    use std::time::Duration;

    use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
    use aws_types::region::Region;
    use inventory_core::record::{FieldId, MemberExclusions};
    use tokio_util::sync::CancellationToken;

    use super::{Claim, ClientCacheKey, Context, ContextOptions};
    use std::fmt::Debug;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    type TestResult = Result<(), Box<dyn Error>>;

    fn ensure(condition: bool, message: &str) -> TestResult {
        if condition {
            Ok(())
        } else {
            Err(std::io::Error::other(message.to_owned()).into())
        }
    }

    fn ensure_eq<T: Debug + PartialEq>(actual: T, expected: T, message: &str) -> TestResult {
        if actual == expected {
            Ok(())
        } else {
            Err(
                std::io::Error::other(format!("{message}: expected {expected:?}, got {actual:?}"))
                    .into(),
            )
        }
    }

    fn options(
        credentials_provider: SharedCredentialsProvider,
        max_body_bytes: usize,
    ) -> Result<ContextOptions, inventory_engine::limiter::ApiError> {
        Ok(ContextOptions {
            region: Region::new("us-east-1"),
            endpoint_url: None,
            credentials_provider,
            credential_scope: "same-label".to_owned(),
            timeout: Duration::from_secs(5),
            max_body_bytes,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(crate::transport::shared_http_client(
                crate::transport::HttpClientOptions::default(),
            )?),
        })
    }

    fn credentials(access_key: &'static str) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(Credentials::new(
            access_key,
            "secret",
            None,
            None,
            "sdk-runtime-test",
        ))
    }
    async fn create_context(
        options: ContextOptions,
    ) -> Result<Context, inventory_engine::limiter::ApiError> {
        let config = aws_types::SdkConfig::builder()
            .region(options.region.clone())
            .credentials_provider(options.credentials_provider.clone())
            .build();
        Context::new(options, config).await
    }

    #[tokio::test]
    async fn client_cache_is_context_local_and_body_limit_scoped() -> TestResult {
        let first = create_context(options(credentials("first"), 64)?).await?;
        let second = create_context(options(credentials("second"), 64)?).await?;

        ensure_eq(
            first.sdk_client("test-service", 64, || 1_u8)?,
            1,
            "first client",
        )?;
        ensure_eq(
            first.sdk_client("test-service", 64, || 2_u8)?,
            1,
            "cached client",
        )?;
        ensure_eq(
            second.sdk_client("test-service", 64, || 3_u8)?,
            3,
            "second client",
        )?;

        let exclusions = MemberExclusions::new([FieldId::new(7)?])?;
        let excluded = first.with_exclusions(exclusions);
        ensure_eq(excluded.exclusions(), exclusions, "configured exclusions")?;
        ensure_eq(
            first.exclusions(),
            MemberExclusions::default(),
            "original exclusions",
        )?;
        ensure_eq(
            excluded.sdk_client("test-service", 64, || 9_u8)?,
            1,
            "excluded client",
        )?;

        let smaller = first.with_max_body_bytes(32)?;
        ensure_eq(
            smaller.sdk_client("test-service", 32, || 4_u8)?,
            4,
            "smaller client",
        )?;
        ensure(
            first.sdk_client("test-service", 32, || 5_u8).is_err(),
            "first sdk_client (small limit) should have failed",
        )?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn unrelated_sdk_clients_build_outside_the_cache_lock() -> TestResult {
        let context = create_context(options(credentials("parallel-cache"), 64)?).await?;
        // Rendezvous inside both builders. If construction ever becomes
        // serialized, fail the assertion instead of hanging the test suite.
        let (first_entered, wait_first) = std::sync::mpsc::channel();
        let (second_entered, wait_second) = std::sync::mpsc::channel();
        let timeout = Duration::from_secs(5);
        let (first, second) = std::thread::scope(|scope| {
            let first_context = context.clone();
            let first = scope.spawn(move || {
                first_context.sdk_client("parallel-a", 64, || {
                    first_entered.send(()).ok()?;
                    wait_second.recv_timeout(timeout).ok()?;
                    Some(1_u8)
                })
            });
            let second_context = context.clone();
            let second = scope.spawn(move || {
                second_context.sdk_client("parallel-b", 64, || {
                    second_entered.send(()).ok()?;
                    wait_first.recv_timeout(timeout).ok()?;
                    Some(2_u8)
                })
            });
            (first.join(), second.join())
        });
        let first = first.map_err(|_| std::io::Error::other("first builder panicked"))??;
        let second = second.map_err(|_| std::io::Error::other("second builder panicked"))??;
        ensure_eq(first, Some(1), "first concurrent client")?;
        ensure_eq(second, Some(2), "second concurrent client")?;
        Ok(())
    }

    #[tokio::test]
    async fn cold_call_scopes_share_config_but_isolate_clients() -> TestResult {
        let context = create_context(options(credentials("fixture"), 64)?).await?;
        for n in [1, 16, 256, 4376, 10000] {
            for i in 0..n {
                let url = format!("https://service-{i}.example");
                let call = || {
                    context.with_call_scope(
                        Region::new("us-east-1"),
                        &url,
                        MemberExclusions::default(),
                        64,
                    )
                };
                let first = call()?;
                let second = call()?;
                ensure(Arc::ptr_eq(&first.region, &second.region), "shared region")?;
                ensure(
                    Arc::ptr_eq(
                        &first.endpoint_url_arc().ok_or("missing url")?,
                        &second.endpoint_url_arc().ok_or("missing url")?,
                    ),
                    "shared endpoint",
                )?;
                ensure_eq(first.sdk_client("test", 64, || i)?, i, "initial client")?;
                ensure_eq(second.sdk_client("test", 64, || -1)?, i, "cached client")?;
            }
            let configs = context.shared.scoped_configs.lock().map_err(|_| "lock")?;
            ensure_eq(configs.regions.len(), 1, "region count")?;
            ensure_eq(
                configs.endpoints.len(),
                usize::try_from(n)?,
                "endpoint count",
            )?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn client_identity_covers_every_scope_dimension() -> TestResult {
        let context = create_context(options(credentials("identity"), 64)?).await?;
        let mut id = 0_u32;
        for service in ["a", "b", "c", "d"] {
            for region in ["us-west-1", "us-west-2", "us-east-1", "us-east-2"] {
                for endpoint in [
                    "https://a.example",
                    "https://b.example",
                    "https://c.example",
                    "https://d.example",
                ] {
                    for limit in [16, 32, 64, 128] {
                        let scope = context.with_call_scope(
                            region,
                            endpoint,
                            MemberExclusions::default(),
                            limit,
                        )?;
                        id = id.checked_add(1).ok_or("fixture overflow")?;
                        ensure_eq(
                            scope.sdk_client(service, limit, || id)?,
                            id,
                            "unsigned client",
                        )?;
                        ensure_eq(
                            scope.sdk_client(service, limit, || u64::from(id))?,
                            u64::from(id),
                            "wide client",
                        )?;
                        ensure_eq(
                            scope.sdk_client(service, limit, || i64::from(id))?,
                            i64::from(id),
                            "signed client",
                        )?;
                        ensure_eq(
                            scope.sdk_client(service, limit, || Some(id))?,
                            Some(id),
                            "optional client",
                        )?;
                    }
                }
            }
        }
        ensure_eq(
            context
                .shared
                .sdk_clients
                .lock()
                .map_err(|_| "cache")?
                .len(),
            1024,
            "unique client identities",
        )
    }

    #[tokio::test]
    async fn ordinary_clients_coalesce_and_recover_from_unwind() -> TestResult {
        let context = create_context(options(credentials("concurrent"), 64)?).await?;
        let attempts = std::sync::atomic::AtomicUsize::new(0);
        let start = std::sync::Barrier::new(16);
        std::thread::scope(|scope| -> TestResult {
            let mut workers = Vec::new();
            for _ in 0..16 {
                workers.push(scope.spawn(|| {
                    start.wait();
                    context.sdk_client("same-key", 64, || attempts.fetch_add(1, Ordering::SeqCst))
                }));
            }
            for worker in workers {
                ensure_eq(
                    worker.join().map_err(|_| "builder panic")??,
                    0,
                    "concurrent client",
                )?;
            }
            Ok(())
        })?;
        ensure_eq(attempts.load(Ordering::SeqCst), 1, "initialization count")?;
        let aborted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            context.sdk_client("retry", 64, || -> u8 {
                std::panic::resume_unwind(Box::new(()))
            })
        }));
        ensure(aborted.is_err(), "expected builder unwind")?;
        ensure_eq(
            context.sdk_client("retry", 64, || 7_u8)?,
            7,
            "initialization retry",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn repeated_scoped_context_reuses_configured_transport() -> TestResult {
        let options = options(credentials("scoped-cache"), 64)?;
        let config = aws_types::SdkConfig::builder()
            .region(options.region.clone())
            .credentials_provider(options.credentials_provider.clone())
            .use_fips(true)
            .use_dual_stack(true)
            .build();
        let context = Context::new(options, config).await?;
        let endpoint = "https://service.example";
        let first = context.with_call_scope(
            Region::new("us-west-2"),
            endpoint,
            MemberExclusions::default(),
            32,
        )?;
        let second = context.with_call_scope(
            Region::new("us-west-2"),
            endpoint,
            MemberExclusions::default(),
            32,
        )?;
        let exclusions = MemberExclusions::new([FieldId::new(7)?])?;
        let excluded =
            context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
        let other_endpoint = context.with_call_scope(
            Region::new("us-west-2"),
            "https://other.example",
            MemberExclusions::default(),
            32,
        )?;
        let other_limit = context.with_call_scope(
            Region::new("us-west-2"),
            endpoint,
            MemberExclusions::default(),
            16,
        )?;
        let other_region =
            context.with_call_scope(Region::new("us-east-1"), endpoint, exclusions, 32)?;
        let reordered =
            context.with_call_scope(Region::new("us-west-2"), endpoint, exclusions, 32)?;
        ensure(
            std::ptr::eq(reordered.sdk_config(), first.sdk_config()),
            "scope with different exclusions did not reuse transport config",
        )?;
        ensure(
            !std::ptr::eq(other_region.sdk_config(), first.sdk_config()),
            "transport config was incorrectly shared across regions",
        )?;
        ensure(
            std::ptr::eq(other_endpoint.sdk_config(), first.sdk_config()),
            "regional transport config was duplicated for another endpoint",
        )?;
        ensure_eq(
            reordered.endpoint_url(),
            first.endpoint_url(),
            "reused endpoint",
        )?;
        ensure_eq(
            other_region.sdk_config().region().map(Region::as_ref),
            Some("us-east-1"),
            "regional transport config",
        )?;
        ensure_eq(
            first.sdk_config().region().map(Region::as_ref),
            Some("us-west-2"),
            "original transport config",
        )?;
        ensure_eq(
            first.exclusions(),
            MemberExclusions::default(),
            "original scoped exclusions",
        )?;
        ensure_eq(excluded.exclusions(), exclusions, "scoped exclusions")?;
        ensure_eq(
            other_endpoint.endpoint_url(),
            Some("https://other.example"),
            "other endpoint",
        )?;
        ensure_eq(other_limit.max_body_bytes(), 16, "other body limit")?;
        ensure_eq(first.endpoint_url(), Some(endpoint), "scoped endpoint")?;
        ensure_eq(first.max_body_bytes(), 32, "scoped body limit")?;
        ensure_eq(second.max_body_bytes(), 32, "reused body limit")?;
        ensure_eq(
            first.sdk_config().use_fips(),
            Some(false),
            "catalog FIPS mode",
        )?;
        ensure_eq(
            first.sdk_config().use_dual_stack(),
            Some(false),
            "catalog dual-stack mode",
        )?;
        ensure_eq(
            context
                .shared
                .scoped_configs
                .lock()
                .map_err(|_| std::io::Error::other("scoped cache poisoned"))?
                .regions
                .values()
                .map(std::collections::HashMap::len)
                .sum::<usize>(),
            3,
            "distinct regional transport configs",
        )?;
        Ok(())
    }
    #[tokio::test]
    async fn discovery_client_cache_is_region_scoped() -> TestResult {
        let context = create_context(options(credentials("discovery"), 64)?).await?;
        let other_region = context.with_scope(Region::new("us-west-2"), None);
        ensure_eq(
            other_region
                .sdk_config()
                .region()
                .map(|region| region.as_ref()),
            Some("us-west-2"),
            "scoped SDK region",
        )?;
        let first = context
            .sdk_client_with_reloader("discovery-service", 64, || async {
                Ok((1_u8, std::future::ready(())))
            })
            .await?;
        let cached = context
            .sdk_client_with_reloader("discovery-service", 64, || async {
                Ok((2_u8, std::future::ready(())))
            })
            .await?;
        let regional = other_region
            .sdk_client_with_reloader("discovery-service", 64, || async {
                Ok((3_u8, std::future::ready(())))
            })
            .await?;

        ensure_eq(first, 1, "first discovery client")?;
        ensure_eq(cached, 1, "cached discovery client")?;
        ensure_eq(regional, 3, "regional discovery client")?;
        Ok(())
    }
    #[tokio::test]
    async fn cached_discovery_client_keeps_one_reloader() -> TestResult {
        let context = create_context(options(credentials("reload-cache"), 64)?).await?;
        let refresh_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let refresh_started = Arc::new(tokio::sync::Notify::new());
        let first_count = refresh_count.clone();
        let first_started = refresh_started.clone();
        let first = context
            .sdk_client_with_reloader("reload-service", 64, || async move {
                Ok((1_u8, async move {
                    first_count.fetch_add(1, Ordering::SeqCst);
                    first_started.notify_one();
                }))
            })
            .await?;
        tokio::time::timeout(Duration::from_secs(5), refresh_started.notified()).await?;
        let cached = context
            .sdk_client_with_reloader("reload-service", 64, || async {
                Ok((2_u8, std::future::ready(())))
            })
            .await?;

        ensure_eq(first, 1, "first reloader client")?;
        ensure_eq(cached, 1, "cached reloader client")?;
        ensure_eq(
            refresh_count.load(Ordering::SeqCst),
            1,
            "reloader refresh count",
        )?;
        Ok(())
    }
    #[tokio::test]
    async fn simultaneous_discovery_misses_share_one_setup() -> TestResult {
        let context = create_context(options(credentials("single-flight"), 64)?).await?;
        let setup_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let started = Arc::new(tokio::sync::Notify::new());
        let first_context = context.clone();
        let second_context = context;
        let first_count = setup_count.clone();
        let second_count = setup_count.clone();
        let first_gate = gate.clone();
        let second_gate = gate.clone();
        let first_started = started.clone();
        let second_started = started.clone();
        let calls = tokio::spawn(async move {
            tokio::join!(
                first_context.sdk_client_with_reloader("single-flight-service", 64, move || {
                    first_count.fetch_add(1, Ordering::SeqCst);
                    first_started.notify_one();
                    async move {
                        match first_gate.acquire().await {
                            Ok(permit) => {
                                permit.forget();
                                Ok((1_u8, std::future::ready(())))
                            }
                            Err(_) => Err(super::SdkServiceError::internal(
                                "discovery setup gate closed",
                            )),
                        }
                    }
                }),
                second_context.sdk_client_with_reloader("single-flight-service", 64, move || {
                    second_count.fetch_add(1, Ordering::SeqCst);
                    second_started.notify_one();
                    async move {
                        match second_gate.acquire().await {
                            Ok(permit) => {
                                permit.forget();
                                Ok((2_u8, std::future::ready(())))
                            }
                            Err(_) => Err(super::SdkServiceError::internal(
                                "discovery setup gate closed",
                            )),
                        }
                    }
                })
            )
        });
        started.notified().await;
        gate.add_permits(1);
        let (first, second) = calls.await?;

        ensure_eq(first?, 1, "first single-flight client")?;
        ensure_eq(second?, 1, "second single-flight client")?;
        ensure_eq(setup_count.load(Ordering::SeqCst), 1, "setup count")?;
        Ok(())
    }

    #[tokio::test]
    async fn discovery_claim_after_leader_completion_uses_cached_client() -> TestResult {
        let context = create_context(options(credentials("discovery-claim-race"), 64)?).await?;
        let key = ClientCacheKey {
            service: "race-service",
            client_type: std::any::TypeId::of::<u8>(),
            region: Arc::clone(&context.region),
            endpoint_url: None,
            max_body_bytes: 64,
        };
        let cell = context.client_cell(key)?;
        let Claim::Leader(guard) = cell.claim::<u8>(true)? else {
            return Err("expected discovery leader".into());
        };
        ensure(
            context.sdk_client("race-service", 64, || 3_u8).is_err(),
            "ordinary builder raced discovery",
        )?;
        guard.publish(9_u8)?;
        let client = context.sdk_client("race-service", 64, || 3_u8)?;
        ensure_eq(client, 9, "cached discovery client")
    }

    #[tokio::test]
    async fn loopback_endpoint_override_never_starts_discovery() -> TestResult {
        let mut options = options(credentials("loopback"), 64)?;
        options.endpoint_url = Some("http://127.0.0.1:9".to_owned());
        let context = create_context(options).await?;
        let called = Arc::new(AtomicBool::new(false));
        let build_called = called.clone();

        let result = context
            .sdk_client_with_reloader("discovery-service", 64, move || async move {
                build_called.store(true, Ordering::SeqCst);
                Ok((1_u8, std::future::ready(())))
            })
            .await;

        ensure(result.is_err(), "endpoint override setup should fail")?;
        ensure(
            !called.load(Ordering::SeqCst),
            "endpoint override should not start discovery",
        )?;
        ensure_eq(
            context.endpoint_url(),
            Some("http://127.0.0.1:9"),
            "endpoint URL",
        )?;
        Ok(())
    }
    #[tokio::test]
    async fn discovery_initialization_preserves_cancellation() -> TestResult {
        let options = options(credentials("cancelled-discovery"), 64)?;
        let cancellation = options.cancellation.clone();
        let context = create_context(options).await?;
        let result = context
            .sdk_client_with_reloader("cancelled-service", 64, move || {
                cancellation.cancel();
                async {
                    std::future::pending::<
                        Result<(u8, std::future::Ready<()>), crate::SdkServiceError>,
                    >()
                    .await
                }
            })
            .await;
        let error_kind = match result {
            Ok(_) => None,
            Err(error) => Some(error.kind),
        };

        ensure_eq(
            error_kind,
            Some(crate::SdkErrorKind::Cancelled),
            "cancelled discovery error kind",
        )?;
        Ok(())
    }
}
