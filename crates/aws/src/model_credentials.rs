mod cache;
mod error;
mod options;
mod roles;

use std::fmt;
use std::sync::Arc;

use aws_config::{BehaviorVersion, retry::RetryConfig};
use aws_credential_types::provider::{ProvideCredentials, SharedCredentialsProvider};
use aws_types::{SdkConfig, region::Region};
use tokio::time::{Instant, timeout, timeout_at};

pub use error::CredentialError;
pub use options::CredentialCacheOptions;
pub use roles::RoleCredentialsOptions;

#[derive(Clone)]
pub struct ProfileCredentials {
    inner: Arc<Inner>,
}

struct Inner {
    provider: SharedCredentialsProvider,
    config: SdkConfig,
    region: Box<str>,
    options: CredentialCacheOptions,
    cache: cache::Cache,
    refresh: tokio::sync::Semaphore,
    published: tokio::sync::Notify,
    admission: tokio::sync::Semaphore,
}

enum Admitted<'a> {
    Published(aws_credential_types::Credentials),
    Leader(tokio::sync::SemaphorePermit<'a>),
}

impl fmt::Debug for ProfileCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProfileCredentials")
            .field("region", &self.inner.region)
            .field("credentials", &"[REDACTED]")
            .finish()
    }
}

impl ProfileCredentials {
    #[tracing::instrument(level = "debug", skip_all, name = "credentials.load")]
    pub async fn load(
        profile: Option<&str>,
        region: Option<&str>,
    ) -> Result<Self, CredentialError> {
        Self::load_with_options(profile, region, CredentialCacheOptions::default()).await
    }

    #[tracing::instrument(level = "debug", skip_all, name = "credentials.configure")]
    pub async fn load_with_options(
        profile: Option<&str>,
        region: Option<&str>,
        options: CredentialCacheOptions,
    ) -> Result<Self, CredentialError> {
        options.validate()?;
        options::validate_profile(profile)?;
        region.map(options::validate_region).transpose()?;
        let config = timeout(
            options.configuration_timeout,
            load_config(profile, region, options),
        )
        .await
        .map_err(|_| CredentialError::Timeout)?;
        Self::from_config_with_options(config, options)
    }

    pub fn from_config(config: SdkConfig) -> Result<Self, CredentialError> {
        Self::from_config_with_options(config, CredentialCacheOptions::default())
    }

    pub fn from_config_with_options(
        config: SdkConfig,
        options: CredentialCacheOptions,
    ) -> Result<Self, CredentialError> {
        options.validate()?;
        let region = config.region().ok_or(CredentialError::UnresolvedRegion)?;
        options::validate_region(region.as_ref())?;
        let region = region.as_ref().into();
        let provider = config
            .credentials_provider()
            .ok_or(CredentialError::MissingProvider)?;
        Ok(Self {
            inner: Arc::new(Inner {
                provider,
                config: bounded_config(config, options),
                region,
                options,
                cache: cache::Cache::default(),
                refresh: tokio::sync::Semaphore::new(1),
                published: tokio::sync::Notify::new(),
                admission: tokio::sync::Semaphore::new(options.max_refresh_waiters),
            }),
        })
    }

    pub fn region(&self) -> &str {
        &self.inner.region
    }

    pub fn source_config(&self) -> SdkConfig {
        self.inner
            .config
            .to_builder()
            .credentials_provider(SharedCredentialsProvider::new(self.clone()))
            .build()
    }

    pub fn try_cached(&self) -> Result<Option<aws_credential_types::Credentials>, CredentialError> {
        self.inner
            .cache
            .read(cache::Now::capture(), |value| value.raw.clone())
    }

    #[tracing::instrument(level = "trace", skip_all, name = "credentials.resolve")]
    pub async fn resolve(&self) -> Result<aws_credential_types::Credentials, CredentialError> {
        if let Some(credentials) = self.try_cached()? {
            return Ok(credentials);
        }
        self.refresh().await
    }

    pub fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(self.clone())
    }

    #[tracing::instrument(level = "trace", skip_all, name = "credentials.resolve_source")]
    async fn resolve_raw(&self) -> Result<aws_credential_types::Credentials, CredentialError> {
        self.resolve().await
    }

    fn cached_raw(&self) -> Result<Option<aws_credential_types::Credentials>, CredentialError> {
        self.inner
            .cache
            .read(cache::Now::capture(), |value| value.raw.clone())
    }

    #[tracing::instrument(level = "debug", skip_all, name = "credentials.refresh")]
    async fn refresh(&self) -> Result<aws_credential_types::Credentials, CredentialError> {
        let Ok(_admission) = self.inner.admission.try_acquire() else {
            // Publication can race the first cache miss. A completed refresh
            // needs neither a waiter slot nor another provider call.
            return self.cached_raw()?.ok_or(CredentialError::Busy);
        };
        let deadline = Instant::now()
            .checked_add(self.inner.options.resolve_timeout)
            .ok_or(CredentialError::InvalidCacheOptions)?;
        // The semaphore elects a replacement if a provider future is cancelled.
        // On publication, all admitted followers can read the result in parallel
        // without passing the refresh permit down the entire queue.
        let acquire = self.inner.refresh.acquire();
        tokio::pin!(acquire);
        let refresh = timeout_at(deadline, async {
            tokio::select! {
                biased;
                () = self.inner.published.notified() => {
                    if let Some(credentials) = self.cached_raw()? {
                        return Ok(Admitted::Published(credentials));
                    }
                    acquire.await
                }
                permit = &mut acquire => permit,
            }
            .map(Admitted::Leader)
            .map_err(|_| CredentialError::CacheUnavailable)
        })
        .await
        .map_err(|_| CredentialError::Timeout)??;
        let _permit = match refresh {
            Admitted::Published(credentials) => return Ok(credentials),
            Admitted::Leader(permit) => permit,
        };
        if let Some(credentials) = self.cached_raw()? {
            return Ok(credentials);
        }
        let loaded = self.fetch(deadline).await;
        let result = self.inner.cache.publish(
            loaded,
            cache::Now::capture(),
            self.inner.options.failure_backoff,
        );
        self.inner.published.notify_waiters();
        result
    }

    #[tracing::instrument(level = "debug", skip_all, name = "credentials.fetch")]
    async fn fetch(&self, deadline: Instant) -> Result<cache::Cached, CredentialError> {
        let raw = timeout_at(deadline, self.inner.provider.provide_credentials())
            .await
            .map_err(|_| CredentialError::Timeout)?
            .map_err(CredentialError::Provider)?;
        cache::Cached::new(raw, cache::Now::capture(), self.inner.options)
    }
}

impl ProvideCredentials for ProfileCredentials {
    fn provide_credentials<'a>(
        &'a self,
    ) -> aws_credential_types::provider::future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        match self.cached_raw() {
            Ok(Some(value)) => {
                aws_credential_types::provider::future::ProvideCredentials::ready(Ok(value))
            }
            Err(error) => aws_credential_types::provider::future::ProvideCredentials::ready(Err(
                error.into_provider(),
            )),
            Ok(None) => aws_credential_types::provider::future::ProvideCredentials::new(async {
                self.resolve_raw()
                    .await
                    .map_err(CredentialError::into_provider)
            }),
        }
    }

    fn fallback_on_interrupt(&self) -> Option<aws_credential_types::Credentials> {
        self.cached_raw().ok().flatten()
    }
}

#[cfg(feature = "sweep-credentials")]
impl inventory_sweep::CredentialSource for ProfileCredentials {
    fn region(&self) -> &str {
        self.region()
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        self.credentials_provider()
    }

    fn sdk_config(&self) -> SdkConfig {
        self.source_config()
    }
}

#[tracing::instrument(level = "debug", skip_all, name = "credentials.load_config")]
async fn load_config(
    profile: Option<&str>,
    region: Option<&str>,
    options: CredentialCacheOptions,
) -> SdkConfig {
    let mut loader = aws_config::defaults(BehaviorVersion::latest())
        .retry_config(RetryConfig::standard().with_max_attempts(1))
        .timeout_config(options.timeouts(None));
    if let Some(name) = profile {
        loader = loader.profile_name(name);
    }
    if let Some(name) = region {
        loader = loader.region(Region::new(name.to_owned()));
    }
    loader.load().await
}

fn bounded_config(config: SdkConfig, options: CredentialCacheOptions) -> SdkConfig {
    let timeouts = options.timeouts(config.timeout_config());
    let mut builder = config
        .to_builder()
        .behavior_version(BehaviorVersion::latest())
        .retry_config(RetryConfig::standard().with_max_attempts(1))
        .timeout_config(timeouts);
    builder.insert_origin("retry_config", aws_types::origin::Origin::shared_config());
    builder.insert_origin("timeout_config", aws_types::origin::Origin::shared_config());
    builder.build()
}

#[cfg(all(test, feature = "sweep-credentials"))]
mod sweep_tests;
#[cfg(test)]
mod tests;
