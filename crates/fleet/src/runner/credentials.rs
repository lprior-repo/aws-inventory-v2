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
                .map_err(|error| role_failure(&error))?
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
                    .map_err(|error| source_failure(&error))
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
                .map(|(item_key, _)| item_key.clone());
            if let Some(present_retired) = retired {
                entries.remove(&present_retired);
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

fn source_failure(error: &CredentialError) -> RunFailure {
    tracing::warn!(%error, "source credentials could not be configured");
    if matches!(error, CredentialError::InvalidProfile) {
        return RunFailure::failed("source_credentials_profile");
    }
    if matches!(
        error,
        CredentialError::InvalidRegion | CredentialError::UnresolvedRegion
    ) {
        return RunFailure::failed("source_credentials_region");
    }
    if matches!(error, CredentialError::MissingProvider) {
        return RunFailure::failed("source_credentials_provider");
    }
    if matches!(error, CredentialError::Timeout) {
        return RunFailure::failed("source_credentials_timeout");
    }
    RunFailure::failed("source_credentials_configuration")
}

fn role_failure(error: &CredentialError) -> RunFailure {
    tracing::warn!(%error, "role credentials could not be configured");
    RunFailure::failed(role_failure_code(error))
}

fn role_failure_code(error: &CredentialError) -> &'static str {
    match error {
        CredentialError::InvalidRoleOptions => "role_options",
        CredentialError::InvalidRegion | CredentialError::UnresolvedRegion => "role_region",
        CredentialError::MissingProvider => "role_source_provider",
        _ => "role_configuration",
    }
}

fn provider_error(error: CredentialError) -> CredentialsError {
    error.into_provider()
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;

    use aws_credential_types::provider::error::CredentialsError;
    use inventory_aws::model_credentials::CredentialError;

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

    use std::sync::Arc;

    use aws_credential_types::provider::ProvideCredentials;
    use inventory_fleet_core::{FleetPlan, Outcome};
    use inventory_sweep::CredentialSource;

    type TestResult = Result<(), Box<dyn Error>>;

    const HOST: inventory_fleet_core::Host = inventory_fleet_core::Host {
        memory: inventory_fleet_core::HostMemory {
            bytes: inventory_fleet_core::FALLBACK_PAGE_MEMORY,
            source: inventory_fleet_core::MemorySource::Fallback,
        },
        parallelism: inventory_fleet_core::Parallelism::Unavailable,
    };

    fn role_target(
        external_id_env: Option<&str>,
    ) -> Result<inventory_fleet_core::Target, Box<dyn Error>> {
        let credentials = match external_id_env {
            Some(name) => format!(
                r#"credentials = {{ kind = "role", arn = "arn:aws:iam::123456789012:role/fleet-reader", external_id_env = "{name}" }}"#
            ),
            None => r#"credentials = { kind = "role", arn = "arn:aws:iam::123456789012:role/fleet-reader" }"#
                .to_owned(),
        };
        let plan = FleetPlan::from_toml(
            format!(
                r#"version = 1
targets = [{{ account = "123456789012", home_region = "us-east-1", {credentials} }}]"#
            )
            .as_bytes(),
            &HOST,
        )?;
        plan.targets()
            .first()
            .cloned()
            .ok_or_else(|| "missing target".into())
    }

    #[test]
    fn credential_setup_failures_keep_distinct_codes() {
        let causes = [
            CredentialError::InvalidRegion,
            CredentialError::MissingProvider,
            CredentialError::InvalidProfile,
            CredentialError::InvalidRoleOptions,
            CredentialError::Timeout,
        ];
        let source = causes
            .iter()
            .map(|cause| super::source_failure(cause).code)
            .collect::<Vec<_>>();
        assert_eq!(
            source,
            [
                "source_credentials_region",
                "source_credentials_provider",
                "source_credentials_profile",
                "source_credentials_configuration",
                "source_credentials_timeout",
            ]
        );
        let role = causes
            .iter()
            .map(|cause| super::role_failure(cause).code)
            .collect::<Vec<_>>();
        assert_eq!(
            role,
            [
                "role_region",
                "role_source_provider",
                "role_configuration",
                "role_options",
                "role_configuration",
            ]
        );
    }

    #[tokio::test]
    async fn role_credentials_load_through_the_assume_role_spec() -> TestResult {
        let sources = super::Sources::new(2, 0)?;
        let tracker = Arc::new(super::CredentialRefreshTracker::new());
        let credentials = sources
            .target(
                &role_target(None)?,
                tracker,
                &super::CancellationToken::new(),
            )
            .await?;
        assert_eq!(credentials.region(), "us-east-1");
        Ok(())
    }

    #[tokio::test]
    async fn role_credentials_reject_a_missing_external_id_environment_name() -> TestResult {
        let sources = super::Sources::new(2, 0)?;
        let tracker = Arc::new(super::CredentialRefreshTracker::new());
        let error = sources
            .target(
                &role_target(Some("FLEET_ROLE_EXTERNAL_ID_UNIT_9QX4T7"))?,
                tracker,
                &super::CancellationToken::new(),
            )
            .await
            .err()
            .ok_or("missing external ID was not rejected")?;
        assert_eq!(error.code, "external_id_environment");
        assert_eq!(error.outcome, Outcome::Failed);
        Ok(())
    }

    #[tokio::test]
    async fn cancelled_role_credential_refresh_fails_the_provider_lookup() -> TestResult {
        let cancel = super::CancellationToken::new();
        cancel.cancel();
        let sources = super::Sources::new(2, 0)?;
        let tracker = Arc::new(super::CredentialRefreshTracker::new());
        let error = sources
            .target(&role_target(None)?, Arc::clone(&tracker), &cancel)
            .await
            .err()
            .ok_or("cancellation was ignored during source load")?;
        assert_eq!(error.code, "credential_cancelled");
        assert_eq!(error.outcome, Outcome::Cancelled);

        let profile = super::ProfileCredentials::load(None, Some("us-east-1")).await?;
        let token = super::CancellationToken::new();
        token.cancel();
        let credentials = super::TargetCredentials {
            profile,
            credential_refresh: tracker,
            cancel: token,
        };
        let next_error = credentials
            .provide_credentials()
            .await
            .err()
            .ok_or("cancelled refresh did not fail the provider lookup")?;
        assert!(
            causes(&next_error)
                .iter()
                .any(|cause| cause == "credential refresh cancelled")
        );
        Ok(())
    }
}
