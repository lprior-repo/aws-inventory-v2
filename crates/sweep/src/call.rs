use std::time::Instant;

use inventory_core::catalog::runtime::{CallablePlan, ResolvedEndpoint};
use inventory_core::record::{Record, Value};
use inventory_engine::limiter::{
    AdmissionPolicy, ApiError, ApiExecutor, ExecutionTimingObserver, RequestClass,
};
use inventory_sdk_runtime::Context;

use super::{
    SweepError,
    input::{InputField, merge_input_value},
};

mod absence;
#[cfg(test)]
mod retry_tests;
use absence::ValidatedResponse;

pub(super) struct Call<'a, 'catalog> {
    pub services: &'a inventory_wire::Services<'catalog>,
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

struct ScopeTimingObserver<'a> {
    metrics: &'a crate::metrics::Accumulators,
    service: &'a str,
    operation: &'a str,
    region: &'a str,
}

impl ScopeTimingObserver<'_> {
    fn record(&self, phase: crate::metrics::PhaseKind, elapsed: std::time::Duration) {
        self.metrics.record_scope_phase(
            self.service,
            self.operation,
            self.region,
            phase,
            crate::metrics::duration_ns(elapsed),
        );
    }
}

impl ExecutionTimingObserver for ScopeTimingObserver<'_> {
    fn internal_admission(&self, elapsed: std::time::Duration) {
        self.record(crate::metrics::PhaseKind::InternalAdmission, elapsed);
    }

    fn attempt_elapsed(&self, elapsed: std::time::Duration, succeeded: bool) {
        let phase = if succeeded {
            crate::metrics::PhaseKind::AttemptSuccess
        } else {
            crate::metrics::PhaseKind::AttemptFailure
        };
        self.record(phase, elapsed);
    }

    fn retry_sleep(&self, elapsed: std::time::Duration) {
        self.record(crate::metrics::PhaseKind::RetrySleep, elapsed);
    }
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

/// Move the initial value into the first invocation. Only a real retry
/// reads the immutable bindings and cursor again.
struct AttemptInputs<'a> {
    base: &'a Record,
    fields: &'a [InputField],
    initial: Option<Value>,
}

impl<'a> AttemptInputs<'a> {
    fn prepare(base: &'a Record, fields: &'a [InputField]) -> Result<Self, SweepError> {
        Ok(Self {
            base,
            fields,
            initial: Some(merge_input_value(base, fields)?),
        })
    }

    fn page(base: &'a Record, fields: &'a [InputField]) -> Result<(Record, Self), SweepError> {
        let inputs = Self::prepare(base, fields)?;
        let initial = inputs
            .initial
            .as_ref()
            .ok_or(SweepError::Operation("missing prepared input"))?;
        Ok((Record::encode(initial)?, inputs))
    }

    fn next_attempt(&mut self) -> Result<Value, ApiError> {
        if let Some(value) = self.initial.take() {
            return Ok(value);
        }
        merge_input_value(self.base, self.fields)
            .map_err(|error| ApiError::Permanent(error.to_string()))
    }
}

// The executor may drop an in-flight SDK future on timeout before retrying.
// Keep that attempt in the trace without reporting a response we never saw.
//
// A finished attempt reports the raw SDK result and a fixed class name. The
// class is one of a closed set of static strings, never error text.
struct AttemptTrace<F: FnOnce(Option<(bool, &'static str)>)>(Option<F>);

impl<F: FnOnce(Option<(bool, &'static str)>)> AttemptTrace<F> {
    fn finish(mut self, ok: bool, class: &'static str) {
        if let Some(emit) = self.0.take() {
            emit(Some((ok, class)));
        }
    }
}

/// Closed vocabulary for the timing trace. Messages, codes and hosts stay out.
fn api_class(error: &ApiError) -> &'static str {
    match error {
        ApiError::Throttled(_) => "throttled",
        ApiError::Transient(_) => "transient",
        ApiError::Denied(_) => "denied",
        ApiError::Permanent(_) => "permanent",
        ApiError::EndpointAbsent => "endpoint_absent",
        ApiError::UnsupportedType(_) => "unsupported",
        ApiError::Timeout => "timeout",
        ApiError::Cancelled => "cancelled",
        ApiError::Exhausted(_) | ApiError::RetryExhausted { .. } => "exhausted",
        ApiError::Prerequisite(_) => "prerequisite",
        ApiError::InvalidConfig(_) => "config",
        ApiError::RetryAfter { .. } => "retry_after",
        ApiError::RetryAfterRejected(_) => "retry_after_rejected",
    }
}

fn call_class<T>(result: &Result<T, SweepError>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(SweepError::Api(error)) => api_class(error),
        Err(_) => "other",
    }
}

impl<F: FnOnce(Option<(bool, &'static str)>)> Drop for AttemptTrace<F> {
    fn drop(&mut self) {
        if let Some(emit) = self.0.take() {
            emit(None);
        }
    }
}

pub(super) struct Schedule {
    bucket: String,
    policy: AdmissionPolicy,
    turn: Option<inventory_engine::limiter::DispatchTurn>,
}

impl Schedule {
    pub(super) fn new(
        account: &str,
        region: &inventory_core::inventory::Region,
        plan: &CallablePlan<'_>,
        class: RequestClass,
        live: bool,
    ) -> Self {
        Self {
            bucket: crate::bucket::plan_key(account, region, plan),
            policy: AdmissionPolicy {
                class,
                throttle_spacing: crate::bucket::throttle_spacing(plan),
                pace_from_start: live && plan.service_name() == "lambda",
            },
            turn: None,
        }
    }

    pub(super) async fn queue(&mut self, executor: &ApiExecutor) -> Result<(), ApiError> {
        self.turn = executor.dispatch_turn(&self.bucket, self.policy).await?;
        Ok(())
    }
}

impl Call<'_, '_> {
    fn discovery(&self) -> Schedule {
        Schedule::new(
            self.account,
            self.scope,
            self.plan,
            RequestClass::Discovery,
            self.endpoint_override.is_none(),
        )
    }

    pub(super) async fn run(&self) -> Result<DecodedResponse, SweepError> {
        self.run_prepared(
            self.context.max_body_bytes(),
            AttemptInputs::prepare(self.base, self.fields)?,
            self.discovery(),
        )
        .await
    }

    pub(super) async fn run_raw(&self) -> Result<DecodedResponse, SweepError> {
        self.run_prepared(
            self.context.max_body_bytes().min(MAX_RAW_RESPONSE_BYTES),
            AttemptInputs::prepare(self.base, self.fields)?,
            self.discovery(),
        )
        .await
    }

    pub(super) async fn run_page(
        &self,
        schedule: Schedule,
    ) -> Result<(DecodedResponse, Record), SweepError> {
        let (canonical, inputs) = AttemptInputs::page(self.base, self.fields)?;
        let response = self
            .run_prepared(self.context.max_body_bytes(), inputs, schedule)
            .await?;
        Ok((response, canonical))
    }

    async fn run_prepared(
        &self,
        max_body_bytes: usize,
        mut inputs: AttemptInputs<'_>,
        schedule: Schedule,
    ) -> Result<DecodedResponse, SweepError> {
        let endpoint_url = match self
            .context
            .regional_endpoint(&self.endpoint.signing_region)
        {
            Some(endpoint) => endpoint,
            None if self.context.requires_regional_scope() => {
                return Err(SweepError::InvalidConfig(
                    "regional emulator config has no route for signing region",
                ));
            }
            None => endpoint_url(
                self.endpoint_override,
                self.endpoint_url,
                &self.endpoint.url,
            ),
        };
        let scoped = if self
            .context
            .for_signing_region(&self.endpoint.signing_region)
            .is_some()
        {
            self.context.with_required_call_scope(
                &self.endpoint.signing_region,
                endpoint_url,
                self.plan.excluded_members(),
                max_body_bytes,
            )?
        } else {
            self.context.with_call_scope(
                &self.endpoint.signing_region,
                endpoint_url,
                self.plan.excluded_members(),
                max_body_bytes,
            )?
        };
        let scoped = scoped.with_timing_scope(self.plan.service_name(), self.scope.as_str());
        let scoped = &scoped;
        let Schedule {
            bucket,
            policy,
            mut turn,
        } = schedule;
        // Allocate an opaque process-local ID only when diagnostics are enabled.
        // Never log account, binding, endpoint, token, payload or error text.
        let trace_id = if tracing::enabled!(target: "inventory_timing", tracing::Level::TRACE) {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        } else {
            0
        };
        let started = Instant::now();
        let mut attempts = 0_u64;
        let observer = ScopeTimingObserver {
            metrics: self.metrics,
            service: self.plan.service_name(),
            operation: self.plan.operation_name(),
            region: self.scope.as_str(),
        };
        let response = self
            .executor
            .execute_scheduled_timed(
                &bucket,
                policy,
                || {
                    drop(turn.take());
                    let attempt_input = inputs.next_attempt();
                    if attempt_input.is_ok() {
                        attempts = attempts.saturating_add(1);
                    }
                    let attempt = attempts;
                    async move {
                        match attempt_input {
                            Ok(input) => self.send_attempt(scoped, input, trace_id, attempt).await,
                            Err(error) => Err(error),
                        }
                    }
                },
                Some(&observer),
            )
            .await;
        let result = match response {
            Ok(response) => self.decode_and_record(response, started, attempts),
            Err(error) => {
                self.record_call(started, attempts, 0);
                Err(error.into())
            }
        };
        tracing::trace!(target: "inventory_timing", kind = "call", trace_id,
            service = self.plan.service_name(), operation = self.plan.operation_name(),
            region = self.scope.as_str(), start_us = self.metrics.offset_us(started),
            elapsed_us = started.elapsed().as_micros(), attempts, ok = result.is_ok(),
            class = call_class(&result));
        result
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
        trace_id: u64,
        attempt: u64,
    ) -> Result<ValidatedResponse, ApiError> {
        let started = Instant::now();
        let trace = AttemptTrace((trace_id != 0).then_some(
            |result: Option<(bool, &'static str)>| {
                tracing::trace!(target: "inventory_timing", kind = "attempt", trace_id, attempt,
                    service = self.plan.service_name(), operation = self.plan.operation_name(),
                    region = self.scope.as_str(), start_us = self.metrics.offset_us(started),
                    elapsed_us = started.elapsed().as_micros(),
                    ok = result.is_some_and(|(ok, _)| ok),
                    dropped = result.is_none(),
                    class = result.map_or("dropped", |(_, class)| class));
            },
        ));
        if let Some(attempts) = &self.metrics.attempts
            && let Err(error) =
                attempts.record(self.plan.service_name(), self.plan.operation_name())
        {
            trace.finish(false, "permanent");
            return Err(ApiError::Permanent(error.to_string()));
        }
        self.metrics.first_aws_request();

        let response = inventory_wire::invoke_at(
            self.services,
            context,
            self.plan.service_name(),
            self.plan.operation_name(),
            input,
            &self.endpoint.signing_name,
        )
        .await;
        self.metrics.aws_response();
        let raw_ok = response.is_ok();
        let result = match response {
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
        };
        // `ok` stays the raw SDK result. The class is read after absence
        // classification, so a reviewed "not present" answer is not a failure.
        let class = match &result {
            Ok(_) if raw_ok => "ok",
            Ok(_) => "absent",
            Err(error) => api_class(error),
        };
        trace.finish(raw_ok, class);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn attempt_trace_records_dropped_future_then_retry_exactly_once() {
        let mut events = Vec::new();
        {
            let pending = async {
                let trace = AttemptTrace(Some(|result| events.push(result)));
                std::future::pending::<()>().await;
                trace.finish(true, "ok");
            };
            tokio::pin!(pending);
            assert!(futures_util::poll!(&mut pending).is_pending());
        }
        AttemptTrace(Some(|result| events.push(result))).finish(true, "ok");
        AttemptTrace(Some(|result| events.push(result))).finish(false, "absent");
        AttemptTrace(Some(|result| events.push(result))).finish(false, "throttled");
        assert_eq!(
            events,
            [
                None,
                Some((true, "ok")),
                Some((false, "absent")),
                Some((false, "throttled"))
            ]
        );
    }
    use crate::credentials::{CredentialSource, TestCredentials};
    use inventory_core::record::{FieldId, Key, Value};
    use inventory_sdk_runtime::{ContextOptions, HttpClientOptions, shared_http_client};
    use std::time::Duration;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    #[test]
    fn prepared_value_encodes_to_the_same_canonical_record_as_merge_input() -> TestResult {
        let base = crate::input::empty_record()?;
        let fields = [InputField {
            path: vec![FieldId::new(17)?].into_boxed_slice(),
            value: Value::Map(std::collections::BTreeMap::from([(
                Key::Name("nested".to_owned()),
                Value::List(vec![Value::Int(23)]),
            )])),
        }];
        let value = merge_input_value(&base, &fields)?;
        let prepared = Record::encode(&value)?;
        let canonical = crate::input::merge_input(&base, &fields)?;
        assert_eq!(prepared.as_bytes(), canonical.as_bytes());
        Ok(())
    }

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
            let scoped = context.with_call_scope(
                "us-west-2",
                endpoint,
                context.exclusions(),
                context.max_body_bytes(),
            )?;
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
                regional_call_scopes: Vec::new(),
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
