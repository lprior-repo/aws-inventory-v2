use std::time::Instant;

use inventory_core::catalog::runtime::{CallablePlan, ResolvedEndpoint};
use inventory_core::record::Record;
use inventory_engine::limiter::{ApiError, ApiExecutor};
use inventory_sdk_runtime::Context;
use inventory_sdk_services::invoke;

use super::{
    SweepError,
    input::{InputField, merge_input_value},
};

mod absence;
#[cfg(test)]
mod retry_tests;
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
    pub child_target: bool,
}

pub(super) struct DecodedResponse {
    pub record: Record,
    pub headers: http::HeaderMap,
    pub http_version: Option<http::Version>,
}
const MAX_RAW_RESPONSE_BYTES: usize = 1_048_576;

fn endpoint_url<'a>(
    endpoint_override: Option<&'a str>,
    explicit_endpoint: Option<&'a str>,
    routed_endpoint: &'a str,
) -> &'a str {
    endpoint_override
        .or(explicit_endpoint)
        .unwrap_or(routed_endpoint)
}

impl Call<'_, '_> {
    pub(super) async fn run(&self) -> Result<DecodedResponse, SweepError> {
        self.run_with_body_limit(self.context.max_body_bytes())
            .await
    }

    pub(super) async fn run_raw(&self) -> Result<DecodedResponse, SweepError> {
        self.run_with_body_limit(self.context.max_body_bytes().min(MAX_RAW_RESPONSE_BYTES))
            .await
    }

    async fn run_with_body_limit(
        &self,
        max_body_bytes: usize,
    ) -> Result<DecodedResponse, SweepError> {
        let endpoint_url = endpoint_url(
            self.endpoint_override,
            self.endpoint_url,
            &self.endpoint.url,
        );
        let scoped = self.context.with_call_scope(
            aws_types::region::Region::new(self.endpoint.signing_region.clone()),
            endpoint_url,
            self.plan.excluded_members(),
            max_body_bytes,
        )?;
        let scoped = &scoped;
        let bucket = crate::bucket::plan_key(self.account, self.scope, self.plan);
        let started = Instant::now();
        let mut input: Option<inventory_core::record::Value> = None;
        let mut attempts = 0_u64;
        let response = self
            .executor
            .execute(&bucket, || {
                attempts = attempts.saturating_add(1);
                let attempt_input = match input.as_ref() {
                    Some(input) => Ok(input.clone()),
                    None => merge_input_value(self.base, self.fields)
                        .inspect(|value| {
                            input = Some(value.clone());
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
            .await;
        match response {
            Ok(response) => self.decode_and_record(response, started, attempts),
            Err(error) => {
                self.record_call(started, attempts, 0);
                Err(error.into())
            }
        }
    }

    fn decode_and_record(
        &self,
        response: ValidatedResponse,
        started: Instant,
        attempts: u64,
    ) -> Result<DecodedResponse, SweepError> {
        let decode_started = Instant::now();
        let decoded = response.decode();
        if decoded.is_ok() {
            self.metrics.decoded(decode_started);
        }
        let pages = if decoded.is_ok() { 1 } else { 0 };
        self.record_call(started, attempts, pages);
        decoded
    }

    fn record_call(&self, started: Instant, attempts: u64, pages: u64) {
        self.metrics.record_scope_call(
            self.plan.service_name(),
            self.plan.operation_name(),
            self.scope.as_str(),
            crate::metrics::elapsed_ns(started),
            pages,
            attempts.saturating_sub(1),
        );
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
        self.metrics.first_aws_request();

        let response = invoke(
            context,
            self.plan.service_name(),
            self.plan.operation_name(),
            input,
        )
        .await;
        self.metrics.aws_response();
        match response {
            Ok(page) => {
                context.record_successful_api_latency(self.plan.service_name(), started.elapsed());
                Ok(ValidatedResponse::Page(page))
            }
            Err(error) => {
                match absence::classify(
                    self.plan,
                    error,
                    self.account,
                    self.scope.as_str(),
                    self.child_target,
                ) {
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
    use inventory_sdk_runtime::{ContextOptions, HttpClientOptions, shared_http_client};
    use std::time::Duration;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    type EndpointCase = (
        Option<&'static str>,
        Option<&'static str>,
        &'static str,
        &'static str,
    );

    fn endpoint_cases() -> [EndpointCase; 5] {
        [
            (
                Some("https://override.example"),
                None,
                "https://modeled.example",
                "https://override.example",
            ),
            (
                None,
                Some("https://discovered.example"),
                "https://modeled.example",
                "https://discovered.example",
            ),
            (
                None,
                None,
                "https://s3-outposts.us-west-2.amazonaws.com",
                "https://s3-outposts.us-west-2.amazonaws.com",
            ),
            (
                None,
                None,
                "https://s3express-control.us-west-2.amazonaws.com",
                "https://s3express-control.us-west-2.amazonaws.com",
            ),
            (
                None,
                None,
                "https://modeled.example",
                "https://modeled.example",
            ),
        ]
    }

    #[tokio::test]
    async fn scoped_context_uses_endpoint_precedence_and_signing_region() -> TestResult {
        let credentials = TestCredentials::new("us-east-1");
        let context = test_context(&credentials).await?;
        for (override_url, explicit_url, routed_url, expected_url) in endpoint_cases() {
            let endpoint = endpoint_url(override_url, explicit_url, routed_url);
            let scoped = context.with_scope(
                aws_types::region::Region::new("us-west-2"),
                Some(endpoint.to_owned()),
            );
            assert_eq!(scoped.endpoint_url(), Some(expected_url));
            assert_eq!(scoped.region().as_ref(), "us-west-2");
        }
        Ok(())
    }

    async fn test_context(credentials: &TestCredentials) -> TestResult<Context> {
        let http_client = shared_http_client(HttpClientOptions::default())?;
        Context::new(
            ContextOptions {
                region: aws_types::region::Region::new("us-east-1"),
                endpoint_url: None,
                credentials_provider: credentials.credentials_provider(),
                credential_scope: "inventory-sweep-endpoint-test".to_owned(),
                timeout: Duration::from_secs(3),
                max_body_bytes: 1_048_576,
                cancellation: tokio_util::sync::CancellationToken::new(),
                statistics: None,
                http_client: Some(http_client),
            },
            credentials.sdk_config(),
        )
        .await
        .map_err(Into::into)
    }
}
