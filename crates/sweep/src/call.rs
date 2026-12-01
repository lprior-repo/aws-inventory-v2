use std::time::Instant;

use inventory_core::catalog::runtime::{CallablePlan, RequestRouting, ResolvedEndpoint};
use inventory_core::record::Record;
use inventory_engine::limiter::{ApiError, ApiExecutor};
use inventory_sdk_runtime::Context;
use inventory_sdk_services::invoke;

use super::{
    SweepError,
    input::{InputField, merge_input_value},
};

mod absence;
use absence::ValidatedResponse;

pub(super) struct Call<'a, 'catalog> {
    pub context: &'a Context,
    pub executor: &'a ApiExecutor,
    pub plan: &'a CallablePlan<'catalog>,
    pub endpoint: &'a ResolvedEndpoint,
    pub endpoint_override: Option<&'a str>,
    pub endpoint_url: Option<&'a str>,
    pub base: &'a Record,
    pub fields: &'a [InputField],
    pub metrics: &'a crate::metrics::Accumulators,
    pub account: &'a str,
    pub scope: &'a inventory_core::inventory::Region,
}

pub(super) struct DecodedResponse {
    pub record: Record,
    pub headers: http::HeaderMap,
    pub http_version: Option<http::Version>,
}

fn endpoint_url<'a>(
    routing: &RequestRouting,
    endpoint_override: Option<&'a str>,
    explicit_endpoint: Option<&'a str>,
    routed_endpoint: &'a str,
) -> Option<&'a str> {
    endpoint_override.or(explicit_endpoint).or_else(|| {
        matches!(
            routing,
            RequestRouting::S3Outposts | RequestRouting::S3ExpressControl
        )
        .then_some(routed_endpoint)
    })
}

impl Call<'_, '_> {
    pub(super) async fn run(&self) -> Result<DecodedResponse, SweepError> {
        self.run_with_body_limit(inventory_core::record::MAX_RECORD_BYTES)
            .await
    }

    pub(super) async fn run_raw(&self) -> Result<DecodedResponse, SweepError> {
        self.run_with_body_limit(1_048_576).await
    }

    async fn run_with_body_limit(
        &self,
        max_body_bytes: usize,
    ) -> Result<DecodedResponse, SweepError> {
        let endpoint_url = endpoint_url(
            self.plan.routing(),
            self.endpoint_override,
            self.endpoint_url,
            &self.endpoint.url,
        );
        let scoped = self
            .context
            .with_exclusions(self.plan.excluded_members())
            .with_scope(
                aws_types::region::Region::new(self.endpoint.signing_region.clone()),
                endpoint_url.map(str::to_owned),
            );
        let scoped = scoped.with_max_body_bytes(max_body_bytes)?;
        let scoped = &scoped;
        let bucket = crate::bucket::plan_key(self.account, self.scope, self.plan);
        let mut input: Option<inventory_core::record::Value> = None;
        let response = self
            .executor
            .execute(&bucket, || {
                let attempt_input = match input.as_ref() {
                    Some(input) => Ok(input.clone()),
                    None => merge_input_value(self.base, self.fields)
                        .map(|value| {
                            input = Some(value.clone());
                            value
                        })
                        .map_err(|error| ApiError::Permanent(error.to_string())),
                };
                async move {
                    match attempt_input {
                        Ok(input) => self.send_attempt(scoped, input).await,
                        Err(error) => Err(error),
                    }
                }
            })
            .await?;
        let started = Instant::now();
        let decoded = response.decode()?;
        self.metrics.decoded(started);
        Ok(decoded)
    }

    async fn send_attempt(
        &self,
        context: &Context,
        input: inventory_core::record::Value,
    ) -> Result<ValidatedResponse, ApiError> {
        if let Some(attempts) = &self.metrics.attempts {
            attempts
                .record(self.plan.service_name(), self.plan.operation_name())
                .map_err(|error| ApiError::Permanent(error.to_string()))?;
        }
        let started = Instant::now();
        match invoke(
            context,
            self.plan.service_name(),
            self.plan.operation_name(),
            input,
        )
        .await
        {
            Ok(page) => {
                context.record_successful_api_latency(self.plan.service_name(), started.elapsed());
                Ok(ValidatedResponse::Page(page))
            }
            Err(error) => {
                match absence::classify(self.plan, error, self.account, self.scope.as_str()) {
                    Ok(absent) => {
                        context.record_successful_api_latency(
                            self.plan.service_name(),
                            started.elapsed(),
                        );
                        Ok(absent)
                    }
                    Err(error) => Err(error),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::{CredentialSource, TestCredentials};
    use inventory_sdk_runtime::ContextOptions;
    use std::time::Duration;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    type EndpointCase = (
        RequestRouting,
        Option<&'static str>,
        Option<&'static str>,
        &'static str,
        Option<&'static str>,
    );

    fn endpoint_cases() -> [EndpointCase; 5] {
        [
            (
                RequestRouting::Regional,
                Some("https://override.example"),
                None,
                "https://modeled.example",
                Some("https://override.example"),
            ),
            (
                RequestRouting::Discovered {
                    operation: "DescribeEndpoints".to_owned(),
                    endpoints_path: Box::new([]),
                    address_path: Box::new([]),
                    cache_minutes_path: Box::new([]),
                    trusted_dns_suffix: "example".to_owned(),
                },
                None,
                Some("https://discovered.example"),
                "https://modeled.example",
                Some("https://discovered.example"),
            ),
            (
                RequestRouting::S3Outposts,
                None,
                None,
                "https://s3-outposts.us-west-2.amazonaws.com",
                Some("https://s3-outposts.us-west-2.amazonaws.com"),
            ),
            (
                RequestRouting::S3ExpressControl,
                None,
                None,
                "https://s3express-control.us-west-2.amazonaws.com",
                Some("https://s3express-control.us-west-2.amazonaws.com"),
            ),
            (
                RequestRouting::Regional,
                None,
                None,
                "https://modeled.example",
                None,
            ),
        ]
    }

    #[tokio::test]
    async fn scoped_context_uses_endpoint_and_signing_region_for_each_route_class() -> TestResult {
        let credentials = TestCredentials::new("us-east-1");
        let context = test_context(&credentials).await?;
        for (routing, override_url, explicit_url, routed_url, expected_url) in endpoint_cases() {
            let endpoint = endpoint_url(&routing, override_url, explicit_url, routed_url);
            let scoped = context.with_scope(
                aws_types::region::Region::new("us-west-2"),
                endpoint.map(str::to_owned),
            );
            assert_eq!(scoped.endpoint_url(), expected_url);
            assert_eq!(scoped.region().as_ref(), "us-west-2");
        }
        Ok(())
    }

    async fn test_context(credentials: &TestCredentials) -> TestResult<Context> {
        Context::new(ContextOptions {
            region: aws_types::region::Region::new("us-east-1"),
            endpoint_url: None,
            credentials_provider: credentials.credentials_provider(),
            credential_scope: "inventory-sweep-endpoint-test".to_owned(),
            timeout: Duration::from_secs(3),
            max_body_bytes: 1_048_576,
            cancellation: tokio_util::sync::CancellationToken::new(),
            statistics: None,
            http_client: None,
        })
        .await
        .map_err(Into::into)
    }
}
