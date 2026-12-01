use std::time::Instant;

use inventory_core::catalog::runtime::{CallablePlan, ResolvedEndpoint};
use inventory_core::record::Record;
use inventory_engine::limiter::{ApiError, ApiExecutor};
use inventory_sdk_runtime::Context;
use inventory_sdk_services::invoke;

use super::{SweepError, input::{InputField, merge_input_value}};

mod absence;
use absence::ValidatedResponse;

pub(super) struct Call<'a, 'catalog> {
    pub context: &'a Context,
    pub executor: &'a ApiExecutor,
    pub plan: &'a CallablePlan<'catalog>,
    pub endpoint: &'a ResolvedEndpoint,
    pub endpoint_override: Option<&'a str>,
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
        let scoped = self
            .context
            .with_exclusions(self.plan.excluded_members())
            .with_scope(
                aws_types::region::Region::new(self.endpoint.signing_region.clone()),
                self.endpoint_override.map(str::to_owned),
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
        response.decode(self.plan, false)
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
                context.record_successful_api_latency(
                    self.plan.service_name(),
                    started.elapsed(),
                );
                Ok(ValidatedResponse::Page(page))
            }
            Err(error) => match absence::classify(
                self.plan,
                error,
                self.account,
                self.scope.as_str(),
            ) {
                Ok(absent) => {
                    context.record_successful_api_latency(
                        self.plan.service_name(),
                        started.elapsed(),
                    );
                    Ok(absent)
                }
                Err(error) => Err(error),
            },
        }
    }
}
