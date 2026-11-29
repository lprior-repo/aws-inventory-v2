use std::{collections::BTreeMap, sync::Arc};

use inventory_aws::model_credentials::{
    CredentialCacheOptions, ProfileCredentials, RoleCredentialsOptions,
};
use inventory_fleet_core::{CredentialSpec, Target};
use inventory_sweep::{CredentialFailure, CredentialSource};
use tokio::sync::{Mutex, OnceCell};
use tokio_util::sync::CancellationToken;

use crate::{CredentialGate, RunFailure};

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

    pub(super) async fn target<'a>(
        &self,
        target: &Target,
        gate: &'a CredentialGate,
        cancel: &CancellationToken,
    ) -> Result<TargetCredentials<'a>, RunFailure> {
        let index = usize::try_from(target.id().ordinal())
            .map_err(|_| RunFailure::failed("credential_target_ordinal"))?;
        let profile = match self.targets.get(index) {
            Some(cell) => cell
                .get_or_try_init(|| self.load_target(target, gate, cancel))
                .await?
                .clone(),
            None => self.load_target(target, gate, cancel).await?,
        };
        Ok(TargetCredentials {
            profile,
            gate,
            cancel: cancel.clone(),
        })
    }

    async fn load_target(
        &self,
        target: &Target,
        gate: &CredentialGate,
        cancel: &CancellationToken,
    ) -> Result<ProfileCredentials, RunFailure> {
        let source = self.source(target, gate, cancel).await?;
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
        gate: &CredentialGate,
        cancel: &CancellationToken,
    ) -> Result<ProfileCredentials, RunFailure> {
        let key = Key {
            profile: target.credentials().source_profile().map(str::to_owned),
            region: target.home_region().to_owned(),
        };
        let cell = self.cell(&key).await?;
        let source = cell
            .get_or_try_init(|| async {
                let _permit = gate.enter(cancel).await?;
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

pub(super) struct TargetCredentials<'a> {
    profile: ProfileCredentials,
    gate: &'a CredentialGate,
    cancel: CancellationToken,
}

impl CredentialSource for TargetCredentials<'_> {
    fn region(&self) -> &str {
        self.profile.region()
    }

    async fn resolve(&self) -> Result<aws_wire::sign::Credentials, CredentialFailure> {
        if let Some(credentials) = self.profile.try_cached().map_err(credential_failure)? {
            return Ok(credentials);
        }
        let _permit = self
            .gate
            .enter(&self.cancel)
            .await
            .map_err(|_| CredentialFailure {
                retryable: false,
                message: "credential admission cancelled".to_owned(),
            })?;
        if let Some(credentials) = self.profile.try_cached().map_err(credential_failure)? {
            return Ok(credentials);
        }
        self.profile.resolve().await.map_err(credential_failure)
    }
}

fn credential_failure(
    error: inventory_aws::model_credentials::CredentialError,
) -> CredentialFailure {
    CredentialFailure {
        retryable: error.is_retryable(),
        message: "cached credential resolution failed".to_owned(),
    }
}
