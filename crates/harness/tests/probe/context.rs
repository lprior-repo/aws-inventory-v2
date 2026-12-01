use super::server::{Server, TestResult};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, RegionId},
};
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};
use inventory_sdk_runtime::{
    Context as SdkContext, ContextOptions, DEFAULT_MAX_BODY_BYTES, HttpClientOptions,
    shared_http_client,
};
use inventory_sweep::{ProbeAnswer, SweepError};
use std::{path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;

pub struct Context {
    executor: ApiExecutor,
    region: RegionId,
    endpoint: String,
    ca_bundle: PathBuf,
}

impl Context {
    pub fn new(server: &Server) -> TestResult<Self> {
        Ok(Self {
            executor: ApiExecutor::new(ExecutorConfig {
                max_attempts: 1,
                ..ExecutorConfig::default()
            })?,
            region: RegionId::parse("us-east-1")?,
            endpoint: server.endpoint()?,
            ca_bundle: server.ca.clone(),
        })
    }

    pub fn executor(&self) -> &ApiExecutor {
        &self.executor
    }

    pub fn region(&self) -> &RegionId {
        &self.region
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub async fn report(&self, catalog: &RuntimeCatalog<'_>) -> TestResult<String> {
        inventory_sweep::validate_sdk_catalog(catalog)?;
        let context = self.sdk_context().await?;
        Ok(inventory_harness::probe::run(
            catalog,
            &context,
            &self.executor,
            &self.region,
            &self.endpoint,
            &[],
        )
        .await?)
    }

    pub async fn once(
        &self,
        catalog: &RuntimeCatalog<'_>,
        service: &str,
        operation: &str,
        account: Option<&AccountId>,
    ) -> TestResult<Result<ProbeAnswer, SweepError>> {
        let context = self.sdk_context().await?;
        let outcome: Result<ProbeAnswer, SweepError> = async {
            inventory_sweep::validate_sdk_catalog(catalog)?;
            let plan = catalog
                .lookup(service, operation)
                .ok_or(SweepError::InvalidConfig("fixture plan missing"))?;
            inventory_sweep::call_once(
                catalog,
                &context,
                &self.executor,
                plan,
                inventory_sweep::ProbeScope {
                    region: &self.region,
                    account,
                    endpoint_override: Some(&self.endpoint),
                },
            )
            .await
        }
        .await;
        Ok(outcome)
    }

    pub async fn sdk_context(&self) -> TestResult<SdkContext> {
        let credentials = Credentials::new("TEST", "TEST", None, None, "probe-test");
        let http_client = shared_http_client(HttpClientOptions {
            extra_ca_pem: Some(std::fs::read(&self.ca_bundle)?),
            ..HttpClientOptions::default()
        })?;
        Ok(SdkContext::new(ContextOptions {
            region: aws_types::region::Region::new("us-east-1"),
            endpoint_url: Some(self.endpoint.clone()),
            credentials_provider: SharedCredentialsProvider::new(credentials),
            credential_scope: "probe-test".into(),
            timeout: Duration::from_secs(10),
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(http_client),
        })
        .await?)
    }
}
