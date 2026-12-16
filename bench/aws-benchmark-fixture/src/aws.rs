use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, ensure};
use aws_config::{
    BehaviorVersion, profile::ProfileFileCredentialsProvider, provider_config::ProviderConfig,
    retry::RetryConfig, timeout::TimeoutConfig,
};
use aws_credential_types::Credentials;
use aws_credential_types::provider::{ProvideCredentials, SharedCredentialsProvider};
use aws_types::{SdkConfig, region::Region};
use inventory_aws::model_credentials::ProfileCredentials;
use tokio_util::sync::CancellationToken;

use crate::{
    limits::{Retry, call},
    model::{Kind, Manifest},
};

#[derive(Clone, Copy)]
pub(crate) enum OperatorMode {
    AssumedRole,
    RootSmoke,
    RootFixture,
}

pub(crate) struct Aws {
    pub(crate) sfn: aws_sdk_sfn::Client,
    pub(crate) lambda: aws_sdk_lambda::Client,
    pub(crate) ddb: aws_sdk_dynamodb::Client,
    pub(crate) rules: aws_sdk_eventbridge::Client,
}

impl Aws {
    pub(crate) fn from_config(sdk: &SdkConfig) -> Self {
        Self {
            sfn: aws_sdk_sfn::Client::new(sdk),
            lambda: aws_sdk_lambda::Client::new(sdk),
            ddb: aws_sdk_dynamodb::Client::new(sdk),
            rules: aws_sdk_eventbridge::Client::new(sdk),
        }
    }

    pub(crate) async fn connect(
        plan: &Manifest,
        profile: &str,
        operator: OperatorMode,
        stop: &CancellationToken,
        load_sdk: impl AsyncFnOnce(&str, &str) -> Result<SdkConfig>,
    ) -> Result<Self> {
        ensure!(
            !profile.trim().is_empty(),
            "a named AWS profile is required"
        );
        let loaded = load_sdk(&plan.region, profile).await?;
        if matches!(operator, OperatorMode::RootFixture) {
            let source = VerifiedRoot {
                sdk: loaded.clone(),
                plan: plan.clone(),
                stop: stop.clone(),
            };
            let checked = ProfileCredentials::from_config(
                loaded
                    .to_builder()
                    .credentials_provider(SharedCredentialsProvider::new(source))
                    .build(),
            )?;
            checked.resolve().await.context("verifying fixture root")?;
            return Ok(Self::from_config(&checked.source_config()));
        }
        let pinned = pin(&loaded, SystemTime::now(), stop).await?;
        verify_identity(&pinned, plan, operator, stop).await?;
        Ok(Self::from_config(&pinned))
    }
}

struct VerifiedRoot {
    sdk: SdkConfig,
    plan: Manifest,
    stop: CancellationToken,
}

impl std::fmt::Debug for VerifiedRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VerifiedRoot")
    }
}

impl VerifiedRoot {
    async fn resolve(&self) -> Result<Credentials> {
        let pinned = pin(&self.sdk, SystemTime::now(), &self.stop).await?;
        verify_identity(&pinned, &self.plan, OperatorMode::RootFixture, &self.stop).await?;
        Ok(pinned
            .credentials_provider()
            .context("no pinned fixture credentials")?
            .provide_credentials()
            .await?)
    }
}

impl ProvideCredentials for VerifiedRoot {
    fn provide_credentials<'a>(
        &'a self,
    ) -> aws_credential_types::provider::future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        aws_credential_types::provider::future::ProvideCredentials::new(async {
            self.resolve()
                .await
                .map_err(aws_credential_types::provider::error::CredentialsError::provider_error)
        })
    }
}

/// Resolves the source provider once and returns an SDK config whose only
/// credentials provider is that exact snapshot.
async fn pin(sdk: &SdkConfig, now: SystemTime, stop: &CancellationToken) -> Result<SdkConfig> {
    let provider = sdk
        .credentials_provider()
        .context("the AWS profile produced no credentials provider")?;
    let resolved = tokio::select! {
        resolved = provider.provide_credentials() => {
            resolved.context("resolving the fixture credentials")?
        }
        () = stop.cancelled() => anyhow::bail!("cancelled while resolving the fixture credentials"),
    };
    let credentials = check_pinnable(resolved, now)?;
    Ok(sdk
        .to_builder()
        .credentials_provider(SharedCredentialsProvider::new(credentials))
        .build())
}

/// Only temporary credentials with a known expiry may be pinned: long-lived
/// keys have no bounded identity, and an unknown expiry cannot be checked.
fn check_pinnable(credentials: Credentials, now: SystemTime) -> Result<Credentials> {
    ensure!(
        credentials.session_token().is_some(),
        "the fixture credentials must be temporary (a session token is required)"
    );
    let expiry = credentials
        .expiry()
        .context("refusing fixture credentials without an expiry")?;
    ensure!(
        expiry > now,
        "the fixture credentials expired at {expiry:?}; refresh the session and rerun"
    );
    Ok(credentials)
}

pub(super) async fn fixture_config(region: &str, profile: &str) -> Result<SdkConfig> {
    let region = Region::new(region.to_owned());
    let timeouts = TimeoutConfig::builder()
        .connect_timeout(Duration::from_secs(5))
        .operation_timeout(Duration::from_secs(35))
        .build();
    // Explicit file provider: unrelated environment credentials and the SDK's
    // default credential chain do not take precedence over the named profile.
    let provider_config = ProviderConfig::without_region()
        .with_region(Some(region.clone()))
        .with_timeout_config(timeouts.clone());
    let provider = ProfileFileCredentialsProvider::builder()
        .profile_name(profile)
        .configure(&provider_config)
        .build();
    let sdk = aws_config::defaults(BehaviorVersion::latest())
        .profile_name(profile)
        .region(region.clone())
        .credentials_provider(provider)
        .retry_config(RetryConfig::disabled())
        .timeout_config(timeouts.clone())
        .load()
        .await;
    let credentials = ProfileCredentials::from_config(sdk.clone())?;
    let mut builder = SdkConfig::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(region)
        .retry_config(RetryConfig::disabled())
        .timeout_config(timeouts)
        .credentials_provider(SharedCredentialsProvider::new(credentials));
    builder
        .set_http_client(sdk.http_client())
        .set_sleep_impl(sdk.sleep_impl())
        .set_identity_cache(sdk.identity_cache());
    Ok(builder.build())
}

/// Checked before any credential is resolved so a too-large root smoke plan
/// fails without touching the operator session.
pub(crate) fn check_operator_plan(plan: &Manifest, operator: OperatorMode) -> Result<()> {
    const SMOKE_LIMIT_PER_KIND: usize = 2;
    if matches!(operator, OperatorMode::RootSmoke) {
        ensure!(
            Kind::ALL
                .into_iter()
                .all(|kind| plan.count(kind) <= SMOKE_LIMIT_PER_KIND),
            "--root-smoke is limited to {SMOKE_LIMIT_PER_KIND} resources per service"
        );
    }
    Ok(())
}

pub(crate) async fn verify_identity(
    sdk: &SdkConfig,
    plan: &Manifest,
    operator: OperatorMode,
    stop: &CancellationToken,
) -> Result<()> {
    let sts = aws_sdk_sts::Client::new(sdk);
    let identity = call(stop, None, "sts:GetCallerIdentity", Retry::Read, || {
        sts.get_caller_identity().send()
    })
    .await?;
    let arn = identity.arn().map_or("<missing>", |value| value);
    let right_account = identity.account() == Some(plan.account.as_str());
    match operator {
        OperatorMode::AssumedRole => {
            let expected = format!(
                "arn:aws:sts::{}:assumed-role/{}/",
                plan.account, plan.operator_role
            );
            ensure!(
                right_account
                    && arn
                        .strip_prefix(&expected)
                        .is_some_and(|session| !session.is_empty()),
                "credential target must be an assumed session of {expected}…; got {arn}"
            );
        }
        OperatorMode::RootSmoke | OperatorMode::RootFixture => {
            let expected = format!("arn:aws:iam::{}:root", plan.account);
            ensure!(
                right_account && arn == expected,
                "root operation requires {expected}; got {arn}"
            );
        }
    }
    Ok(())
}
