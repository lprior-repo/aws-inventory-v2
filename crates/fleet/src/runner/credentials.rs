use std::{collections::BTreeMap, sync::Arc};

use aws_credential_types::{
    Credentials,
    provider::{ProvideCredentials, SharedCredentialsProvider, error::CredentialsError, future},
};
use inventory_aws::model_credentials::{
    CredentialCacheOptions, CredentialError, ProfileCredentials, RoleCredentialsOptions,
};
use inventory_fleet_core::{CredentialSpec, Target};
use inventory_sweep::CredentialSource;
use tokio::sync::{Mutex, OnceCell};
use tokio_util::sync::CancellationToken;

use crate::{RunFailure, admission::CredentialRefreshTracker};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    profile: Option<String>,
    region: String,
}

/// Configuration loading is single-flight and reused across targets with the
/// same profile and regional STS endpoint. The cache never exceeds the active
/// account window; evicting an entry does not revoke credentials already cloned.
pub(super) struct Sources {
    entries: Mutex<BTreeMap<Key, Arc<OnceCell<ProfileCredentials>>>>,
    maximum: usize,
    targets: Vec<OnceCell<ProfileCredentials>>,
}

impl Sources {
    pub(super) fn new(maximum: usize, retained: usize) -> Result<Self, RunFailure> {
        if maximum == 0 || retained > inventory_fleet_core::MAX_ACCOUNTS {
            return Err(RunFailure::failed("credential_cache_bounds"));
        }
        let mut targets = Vec::new();
        targets
            .try_reserve_exact(retained)
            .map_err(|_| RunFailure::failed("credential_cache_capacity"))?;
        targets.resize_with(retained, OnceCell::new);
        Ok(Self {
            entries: Mutex::new(BTreeMap::new()),
            maximum,
            targets,
        })
    }

    pub(super) async fn target(
        &self,
        target: &Target,
        credential_refresh: Arc<CredentialRefreshTracker>,
        cancel: &CancellationToken,
    ) -> Result<TargetCredentials, RunFailure> {
        let index = usize::try_from(target.id().ordinal())
            .map_err(|_| RunFailure::failed("credential_target_ordinal"))?;
        let profile = match self.targets.get(index) {
            Some(cell) => cell
                .get_or_try_init(|| self.load_target(target, &credential_refresh, cancel))
                .await?
                .clone(),
            None => {
                self.load_target(target, &credential_refresh, cancel)
                    .await?
            }
        };
        Ok(TargetCredentials {
            profile,
            credential_refresh,
            cancel: cancel.clone(),
        })
    }

    async fn load_target(
        &self,
        target: &Target,
        credential_refresh: &CredentialRefreshTracker,
        cancel: &CancellationToken,
    ) -> Result<ProfileCredentials, RunFailure> {
        let source = self.source(target, credential_refresh, cancel).await?;
        let profile = match target.credentials() {
            CredentialSpec::Default | CredentialSpec::Profile { .. } => source,
            CredentialSpec::Role {
                arn,
                session_name,
                external_id_env,
                duration_seconds,
                ..
            } => {
                let external_id = external_id_env
                    .as_ref()
                    .map(|name| {
                        std::env::var(name)
                            .map_err(|_| RunFailure::failed("external_id_environment"))
                    })
                    .transpose()?;
                let options = RoleCredentialsOptions {
                    role_arn: arn.clone(),
                    sts_region: target.home_region().to_owned(),
                    session_name: session_name.clone(),
                    external_id,
                    duration_seconds: u32::from(*duration_seconds),
                };
                ProfileCredentials::load_role(
                    &source.source_config(),
                    &options,
                    CredentialCacheOptions::default(),
                )
                .await
                .map_err(|_| RunFailure::failed("role_configuration"))?
            }
        };
        Ok(profile)
    }

    async fn source(
        &self,
        target: &Target,
        credential_refresh: &CredentialRefreshTracker,
        cancel: &CancellationToken,
    ) -> Result<ProfileCredentials, RunFailure> {
        let key = Key {
            profile: target.credentials().source_profile().map(str::to_owned),
            region: target.home_region().to_owned(),
        };
        let cell = self.cell(&key).await?;
        let source = cell
            .get_or_try_init(|| async {
                let _refresh = credential_refresh.track(cancel)?;
                ProfileCredentials::load(key.profile.as_deref(), Some(&key.region))
                    .await
                    .map_err(|_| RunFailure::failed("source_credentials_configuration"))
            })
            .await?;
        Ok(source.clone())
    }

    async fn cell(&self, key: &Key) -> Result<Arc<OnceCell<ProfileCredentials>>, RunFailure> {
        let mut entries = self.entries.lock().await;
        if let Some(entry) = entries.get(key) {
            return Ok(Arc::clone(entry));
        }
        if entries.len() >= self.maximum {
            let retired = entries
                .iter()
                .find(|(_, cell)| Arc::strong_count(cell) == 1)
                .map(|(key, _)| key.clone());
            if let Some(retired) = retired {
                entries.remove(&retired);
            } else {
                return Err(RunFailure::failed("source_cache_capacity"));
            }
        }
        let cell = Arc::new(OnceCell::new());
        entries.insert(key.clone(), Arc::clone(&cell));
        Ok(cell)
    }
}

#[derive(Clone)]
pub(super) struct TargetCredentials {
    profile: ProfileCredentials,
    credential_refresh: Arc<CredentialRefreshTracker>,
    cancel: CancellationToken,
}

impl std::fmt::Debug for TargetCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TargetCredentials").finish_non_exhaustive()
    }
}

impl CredentialSource for TargetCredentials {
    fn region(&self) -> &str {
        self.profile.region()
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(self.clone())
    }

    fn sdk_config(&self) -> aws_types::SdkConfig {
        self.profile
            .source_config()
            .to_builder()
            .credentials_provider(SharedCredentialsProvider::new(self.clone()))
            .build()
    }
}

impl ProvideCredentials for TargetCredentials {
    fn provide_credentials<'a>(&'a self) -> future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        match self.profile.try_cached() {
            Ok(Some(credentials)) => future::ProvideCredentials::ready(Ok(credentials)),
            Err(error) => future::ProvideCredentials::ready(Err(provider_error(error))),
            Ok(None) => future::ProvideCredentials::new(async {
                let _refresh = self.credential_refresh.track(&self.cancel).map_err(|_| {
                    CredentialsError::provider_error("credential refresh cancelled")
                })?;
                if let Some(credentials) = self.profile.try_cached().map_err(provider_error)? {
                    return Ok(credentials);
                }
                self.profile.resolve().await.map_err(provider_error)
            }),
        }
    }

    fn fallback_on_interrupt(&self) -> Option<Credentials> {
        match self.profile.try_cached() {
            Ok(credentials) => credentials,
            Err(error) => {
                tracing::warn!(%error, "interrupt fallback could not read cached credentials");
                None
            }
        }
    }
}

/// Keeps the redacted throttle marker that sdk-runtime classifies as Throttled.
fn provider_error(error: CredentialError) -> CredentialsError {
    error.into_provider()
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;

    use aws_credential_types::provider::error::CredentialsError;
    use inventory_aws::model_credentials::CredentialError;

    /// Display matches `aws-sdk-sts` `AssumeRoleError::Unhandled`.
    #[derive(Debug)]
    struct UnhandledSts(&'static str);

    impl fmt::Display for UnhandledSts {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "unhandled error ({})", self.0)
        }
    }

    impl Error for UnhandledSts {}

    fn causes(error: &CredentialsError) -> Vec<String> {
        let mut found = Vec::new();
        let mut current: Option<&(dyn Error + 'static)> = Some(error);
        while let Some(cause) = current {
            found.push(cause.to_string());
            current = cause.source();
        }
        found
    }

    #[test]
    fn provider_error_keeps_the_throttle_signal() {
        let throttled = super::provider_error(CredentialError::Provider(
            CredentialsError::provider_error(UnhandledSts("Throttling")),
        ));
        assert!(
            causes(&throttled)
                .iter()
                .any(|cause| cause == "AWS credential provider was throttled"),
            "{:?}",
            causes(&throttled)
        );
        assert!(matches!(throttled, CredentialsError::ProviderError(_)));
        let absent = super::provider_error(CredentialError::Provider(
            CredentialsError::not_loaded_no_source(),
        ));
        assert!(matches!(absent, CredentialsError::InvalidConfiguration(_)));
    }
}
