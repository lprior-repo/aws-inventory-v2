use std::time::{Instant, SystemTime};

use crate::{CredentialFailure, CredentialSource};
use aws_wire::{
    request::Protocol,
    sign::{Body, PathMode, PayloadHeader, Region, Request, Scope, SigningName},
    transport::{Client, Response},
};
use inventory_core::catalog::runtime::{
    CallablePlan, PlanPurpose, ResolvedEndpoint, RuntimeProtocol, TokenPlacement, TokenSelection,
};
use inventory_core::record::Record;
use inventory_engine::limiter::{ApiError, ApiExecutor, RetryKind};

use super::execution::page::cursor;
use super::{SweepError, input::InputField, request};

mod absence;
use absence::ValidatedResponse;

pub(super) struct Call<'a, 'catalog, C: CredentialSource> {
    pub client: &'a Client,
    pub executor: &'a ApiExecutor,
    pub credentials: &'a C,
    pub plan: &'a CallablePlan<'catalog>,
    pub endpoint: &'a ResolvedEndpoint,
    pub url: &'a str,
    pub emulator_endpoint_override: bool,
    pub base: &'a Record,
    pub fields: &'a [InputField],
    pub metrics: &'a crate::metrics::Accumulators,
    pub account: &'a str,
    pub scope: &'a inventory_core::inventory::Region,
}

pub(super) struct DecodedResponse {
    pub record: Record,
    pub headers: http::HeaderMap,
    pub http_version: http::Version,
}

struct SentResponse {
    response: Response,
    sent_at: Instant,
}

struct TimedValidatedResponse {
    response: ValidatedResponse,
    sent_at: Instant,
}

impl TimedValidatedResponse {
    fn decode(
        self,
        plan: &CallablePlan<'_>,
        emulator_numeric_timestamps: bool,
        client: &Client,
    ) -> Result<DecodedResponse, SweepError> {
        let accepted_absence = matches!(&self.response, ValidatedResponse::Absent(_));
        let result = self.response.decode(plan, emulator_numeric_timestamps);
        if result.is_ok() || accepted_absence {
            client.record_successful_api_latency(plan.service_name(), self.sent_at.elapsed());
        }
        result
    }
}

impl<C: CredentialSource> Call<'_, '_, C> {
    pub(super) async fn run(&self) -> Result<DecodedResponse, SweepError> {
        self.run_with_clock(SystemTime::now, || {
            request::encode(self.plan, self.url, self.base, self.fields)
        })
        .await
    }

    async fn run_with_clock(
        &self,
        now: impl Fn() -> SystemTime,
        encode: impl Fn() -> Result<http::Request<bytes::Bytes>, SweepError>,
    ) -> Result<DecodedResponse, SweepError> {
        let bucket = crate::bucket::plan_key(self.account, self.scope, self.plan);
        let request = encode();
        let response = self
            .executor
            .execute(&bucket, || async {
                let request = request.as_ref().map_err(permanent)?.clone();
                self.send_attempt(request, &now).await
            })
            .await?;
        let started = Instant::now();
        let response = response.decode(self.plan, self.emulator_endpoint_override, self.client);
        self.metrics.decoded(started);
        response
    }

    pub(super) async fn run_raw(&self) -> Result<DecodedResponse, SweepError> {
        let bucket = crate::bucket::plan_key(self.account, self.scope, self.plan);
        let request = request::encode(self.plan, self.url, self.base, self.fields);
        let response = self
            .executor
            .execute(&bucket, || async {
                let request = request.as_ref().map_err(permanent)?.clone();
                self.send_attempt(request, &SystemTime::now).await
            })
            .await?;
        let (response, sent_at) = match response {
            TimedValidatedResponse {
                response: ValidatedResponse::Page(response),
                sent_at,
            } => (response, sent_at),
            TimedValidatedResponse {
                response: ValidatedResponse::Absent(reason),
                sent_at,
            } => {
                self.client
                    .record_successful_api_latency(self.plan.service_name(), sent_at.elapsed());
                return Err(SweepError::Absent(reason));
            }
        };
        if response.body.len() > 1_048_576 {
            return Err(SweepError::Operation(
                "comparison wire response exceeds one MiB",
            ));
        }
        let limits = if self.emulator_endpoint_override {
            aws_wire::response::DecodeLimits::default()
                .preserve_raw_values()
                .allow_emulator_numeric_timestamps()
        } else {
            aws_wire::response::DecodeLimits::default().preserve_raw_values()
        };
        let context = aws_wire::response::ResponseContext {
            service: self.plan.service(),
            operation: self.plan.operation(),
            protocol: protocol(self.plan.protocol()),
            body: &response.body,
            headers: &response.headers,
            status: response.status,
            limits,
        };
        let record = aws_wire::response::decode(context)?;
        self.client
            .record_successful_api_latency(self.plan.service_name(), sent_at.elapsed());
        Ok(DecodedResponse {
            record,
            headers: response.headers,
            http_version: response.version,
        })
    }

    async fn send_attempt(
        &self,
        request: http::Request<bytes::Bytes>,
        now: &impl Fn() -> SystemTime,
    ) -> Result<TimedValidatedResponse, ApiError> {
        let credentials = self.credentials.resolve().await.map_err(credential_error)?;
        let scope = Scope {
            region: Region::new(&self.endpoint.signing_region).map_err(permanent)?,
            name: SigningName::new(&self.endpoint.signing_name).map_err(permanent)?,
        };
        if let Some(attempts) = &self.metrics.attempts {
            attempts
                .record(self.plan.service_name(), self.plan.operation_name())
                .map_err(permanent)?;
        }
        let started = Instant::now();
        let sent_response = sign_and_send(self, request, &credentials, &scope, now()).await;
        let status = sent_response
            .as_ref()
            .ok()
            .map(|sent| sent.response.status.as_u16());
        let result = sent_response.and_then(|sent| {
            validate_status(self.plan, sent.response, self.account, self.scope.as_str()).map(
                |response| TimedValidatedResponse {
                    response,
                    sent_at: sent.sent_at,
                },
            )
        });
        tracing::debug!(
            service = self.plan.service_name(),
            operation = self.plan.operation_name(),
            elapsed_ms = started.elapsed().as_millis(),
            status,
            error = ?result.as_ref().err(),
            "sweep API attempt completed"
        );
        result
    }
}

async fn sign_and_send(
    call: &Call<'_, '_, impl CredentialSource>,
    request: http::Request<bytes::Bytes>,
    credentials: &aws_wire::sign::Credentials,
    scope: &Scope<'_>,
    now: SystemTime,
) -> Result<SentResponse, ApiError> {
    let (mut parts, body) = request.into_parts();
    let signature = signature(call, &parts, &body, credentials, scope, now)?;
    parts.headers.extend(signature);
    let sent_at = Instant::now();
    let response = call
        .client
        .send(http::Request::from_parts(parts, body))
        .await
        .map_err(transport)?;
    Ok(SentResponse { response, sent_at })
}

fn signature(
    call: &Call<'_, '_, impl CredentialSource>,
    parts: &http::request::Parts,
    body: &[u8],
    credentials: &aws_wire::sign::Credentials,
    scope: &Scope<'_>,
    now: SystemTime,
) -> Result<http::HeaderMap, ApiError> {
    aws_wire::sign::sign(
        credentials,
        scope,
        now,
        Request {
            method: &parts.method,
            uri: &parts.uri.to_string(),
            headers: &parts.headers,
            body: Body::Bytes(body),
            payload_header: payload_header(
                call.endpoint.path_mode,
                call.plan.service_name(),
                call.plan.operation_name(),
            ),
        },
        path_mode(call.endpoint.path_mode),
    )
    .map_err(permanent)
}

fn payload_header(
    mode: inventory_core::catalog::runtime::EndpointPathMode,
    service_name: &str,
    operation_name: &str,
) -> PayloadHeader {
    match (
        mode,
        service_name == "s3" && operation_name == "ListBuckets",
    ) {
        (inventory_core::catalog::runtime::EndpointPathMode::S3, _) | (_, true) => {
            PayloadHeader::Include
        }
        (inventory_core::catalog::runtime::EndpointPathMode::Standard, false) => {
            PayloadHeader::Omit
        }
    }
}

fn decode_response(
    plan: &CallablePlan<'_>,
    response: Response,
    emulator_numeric_timestamps: bool,
) -> Result<DecodedResponse, SweepError> {
    let tag_endpoint = matches!(plan.purpose(), PlanPurpose::TagEndpoint(_));
    let record = decode_record(plan, &response, tag_endpoint, emulator_numeric_timestamps)?;
    if !tag_endpoint {
        confirm_truncation_presence(plan, &record)?;
    }
    Ok(DecodedResponse {
        record,
        headers: response.headers,
        http_version: response.version,
    })
}

fn truncation_false_marker(
    plan: &CallablePlan<'_>,
) -> Result<Option<(usize, inventory_core::record::FieldId)>, SweepError> {
    let Some(path) = plan.pagination().truncated_path.as_deref() else {
        return Ok(None);
    };
    if path.is_empty() {
        return Err(SweepError::Model(
            inventory_core::catalog::CatalogError::Reference,
        ));
    }
    let mut fields = path.iter();
    let mut target = plan.operation().output()?;
    while let Some(field) = fields.next() {
        let inventory_core::catalog::Target::Shape(index) = target else {
            return Err(SweepError::Model(
                inventory_core::catalog::CatalogError::Reference,
            ));
        };
        let shape = plan.service().shape(index)?.ok_or(SweepError::Model(
            inventory_core::catalog::CatalogError::Reference,
        ))?;
        let member = shape
            .members()?
            .find_map(|entry| match entry {
                Ok(member) if member.id == *field => Some(Ok(member)),
                Ok(_) => None,
                Err(error) => Some(Err(error)),
            })
            .transpose()?
            .ok_or(SweepError::Model(
                inventory_core::catalog::CatalogError::Reference,
            ))?;
        if fields.as_slice().is_empty() {
            return Ok(Some((index, *field)));
        }
        target = member.target;
    }
    Ok(None)
}

fn decode_record(
    plan: &CallablePlan<'_>,
    response: &Response,
    preserve_presence: bool,
    emulator_numeric_timestamps: bool,
) -> Result<Record, SweepError> {
    let limits =
        aws_wire::response::DecodeLimits::default().excluding_members(plan.excluded_members());
    let limits = match truncation_false_marker(plan)? {
        Some((shape_index, field)) => limits.preserve_false_truncation_presence(shape_index, field),
        None => limits,
    };
    let limits = if emulator_numeric_timestamps {
        limits.allow_emulator_numeric_timestamps()
    } else {
        limits
    };
    let limits = if preserve_presence {
        let limits = limits.preserve_field_presence();
        // A tag endpoint may end with an explicit null cursor (X-Ray).
        // Keep tag data strict; only the reviewed root cursor may be null.
        if let [token] = plan.pagination().tokens.as_ref()
            && token.selection == TokenSelection::Value
            && let TokenPlacement::Body(path) = &token.response_placement
            && let [field] = path.as_ref()
        {
            limits.preserve_json_null_root_field(*field)
        } else {
            limits
        }
    } else {
        limits
    };
    let context = aws_wire::response::ResponseContext {
        service: plan.service(),
        operation: plan.operation(),
        protocol: protocol(plan.protocol()),
        body: &response.body,
        headers: &response.headers,
        status: response.status,
        limits,
    };
    aws_wire::response::decode(context).map_err(SweepError::from)
}

fn confirm_truncation_presence(plan: &CallablePlan<'_>, record: &Record) -> Result<(), SweepError> {
    cursor::truncation_flag(plan.pagination(), record).map(|_| ())
}

fn validate_status(
    plan: &CallablePlan<'_>,
    response: Response,
    account: &str,
    region: &str,
) -> Result<ValidatedResponse, ApiError> {
    if response.status.is_success() {
        return Ok(ValidatedResponse::Page(response));
    }
    let context = aws_wire::response::ResponseContext {
        service: plan.service(),
        operation: plan.operation(),
        protocol: protocol(plan.protocol()),
        body: &response.body,
        headers: &response.headers,
        status: response.status,
        limits: aws_wire::response::DecodeLimits::default(),
    };
    match aws_wire::response::errors::decode(context) {
        Ok(error) => absence::classify(plan, error, context, account, region),
        Err(error) => Err(status_fallback(response.status, &response.headers, &error)),
    }
}

fn classify_service(
    error: aws_wire::response::errors::ServiceError,
    status: http::StatusCode,
) -> ApiError {
    use aws_wire::response::errors::ErrorClass;

    let message = if error.code.is_some() {
        error.to_string()
    } else {
        format!("HTTP {status}")
    };
    let code = error.code.as_deref();
    let class = if is_throttle_status(status) || is_throttle_code(code) {
        ErrorClass::Throttle
    } else if let Some(class) = deterministic_error_class(code) {
        class
    } else if is_transient_status(status) || is_transient_code(code) {
        ErrorClass::Retryable
    } else {
        error.class
    };
    match class {
        ErrorClass::Throttle => match error.retry_after {
            Some(duration) => retry_after(message, duration, RetryKind::Throttled),
            None => ApiError::Throttled(message),
        },
        ErrorClass::Retryable | ErrorClass::ExpiredToken | ErrorClass::ExpiredSignature => {
            match error.retry_after {
                Some(duration) => retry_after(message, duration, RetryKind::Transient),
                None => ApiError::Transient(message),
            }
        }
        ErrorClass::AccessDenied => ApiError::Denied(message),
        ErrorClass::NotSupported => ApiError::UnsupportedType(message),
        ErrorClass::Fatal => ApiError::Permanent(message),
    }
}

fn deterministic_error_class(code: Option<&str>) -> Option<aws_wire::response::errors::ErrorClass> {
    use aws_wire::response::errors::ErrorClass;
    match error_code_name(code)? {
        "AccessDenied"
        | "AccessDeniedException"
        | "UnrecognizedClient"
        | "UnrecognizedClientException" => Some(ErrorClass::AccessDenied),
        "InvalidAction"
        | "UnknownOperation"
        | "UnknownOperationException"
        | "UnknownOperationError"
        | "UnknownService"
        | "UnknownEndpoint" => Some(ErrorClass::NotSupported),
        "OptInRequired" | "ValidationException" | "AmbiguousService" => Some(ErrorClass::Fatal),
        _ => None,
    }
}

/// AWS SDK standard retry table. Throttles retry without consuming an attempt; transient
/// failures consume one. Status and code checks share these tables.
const THROTTLE_STATUS: u16 = 429;
const THROTTLE_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottledException",
    "TooManyRequests",
    "TooManyRequestsException",
    "ProvisionedThroughputExceededException",
    "TransactionInProgressException",
    "RequestLimitExceeded",
    "BandwidthLimitExceeded",
    "LimitExceededException",
    "RequestThrottled",
    "SlowDown",
    "PriorRequestNotComplete",
    "EC2ThrottledException",
];
const TRANSIENT_STATUSES: &[u16] = &[500, 502, 503, 504];
const TRANSIENT_CODES: &[&str] = &[
    "RequestTimeout",
    "RequestTimeoutException",
    "InternalError",
    "InternalFailure",
    "InternalServerError",
    "ServiceUnavailable",
    "ServiceUnavailableException",
    "Unavailable",
];

fn is_throttle_status(status: http::StatusCode) -> bool {
    status.as_u16() == THROTTLE_STATUS
}

fn is_throttle_code(code: Option<&str>) -> bool {
    error_code_name(code).is_some_and(|name| THROTTLE_CODES.contains(&name))
}

fn is_transient_status(status: http::StatusCode) -> bool {
    TRANSIENT_STATUSES.contains(&status.as_u16())
}

fn is_transient_code(code: Option<&str>) -> bool {
    error_code_name(code).is_some_and(|name| TRANSIENT_CODES.contains(&name))
}

fn error_code_name(code: Option<&str>) -> Option<&str> {
    code.and_then(|value| value.rsplit(['#', ':']).next())
}

fn retry_after(message: String, duration: std::time::Duration, kind: RetryKind) -> ApiError {
    ApiError::RetryAfter {
        kind,
        message,
        retry_after: inventory_engine::limiter::RetryAfter::Delay(duration),
    }
}

fn status_fallback(
    status: http::StatusCode,
    headers: &http::HeaderMap,
    error: &aws_wire::response::DecodeError,
) -> ApiError {
    let message = format!("HTTP {status}: {error}");
    let retry = aws_wire::response::errors::parse_retry_after_header(headers);
    let kind = if is_throttle_status(status) {
        RetryKind::Throttled
    } else if is_transient_status(status) {
        RetryKind::Transient
    } else if matches!(status.as_u16(), 401 | 403) {
        return ApiError::Denied(message);
    } else {
        return ApiError::Permanent(message);
    };
    match (retry, kind) {
        (Some(duration), kind) => retry_after(message, duration, kind),
        (None, RetryKind::Throttled) => ApiError::Throttled(message),
        (None, _) => ApiError::Transient(message),
    }
}

fn credential_error(error: CredentialFailure) -> ApiError {
    if error.retryable {
        ApiError::Transient(error.message)
    } else {
        ApiError::Permanent(error.message)
    }
}

fn transport(error: aws_wire::transport::TransportError) -> ApiError {
    let message = error.to_string();
    match error {
        aws_wire::transport::TransportError::NameResolution => ApiError::EndpointAbsent,
        aws_wire::transport::TransportError::Resolver(_) => ApiError::Transient(message),
        aws_wire::transport::TransportError::Timeout => ApiError::Timeout,
        aws_wire::transport::TransportError::Connect(source)
        | aws_wire::transport::TransportError::Io(source)
            if has_transient_socket_error(source.as_ref()) =>
        {
            ApiError::Transient(message)
        }
        aws_wire::transport::TransportError::Io(source) if has_timeout(source.as_ref()) => {
            ApiError::Timeout
        }
        aws_wire::transport::TransportError::Tls(source)
            if has_io_kind(source.as_ref(), std::io::ErrorKind::UnexpectedEof) =>
        {
            ApiError::Transient(message)
        }
        _ => ApiError::Permanent(message),
    }
}

fn has_transient_socket_error(error: &(dyn std::error::Error + 'static)) -> bool {
    [
        std::io::ErrorKind::ConnectionReset,
        std::io::ErrorKind::ConnectionRefused,
        std::io::ErrorKind::ConnectionAborted,
        std::io::ErrorKind::BrokenPipe,
    ]
    .into_iter()
    .any(|kind| has_io_kind(error, kind))
}

fn has_timeout(error: &(dyn std::error::Error + 'static)) -> bool {
    has_io_kind(error, std::io::ErrorKind::TimedOut)
}

fn has_io_kind(error: &(dyn std::error::Error + 'static), kind: std::io::ErrorKind) -> bool {
    std::iter::successors(Some(error), |source| source.source())
        .take(16)
        .any(|source| {
            source
                .downcast_ref::<std::io::Error>()
                .is_some_and(|io_error| io_error.kind() == kind)
        })
}

fn permanent(error: impl std::fmt::Display) -> ApiError {
    ApiError::Permanent(error.to_string())
}

fn protocol(protocol: RuntimeProtocol) -> Protocol {
    match protocol {
        RuntimeProtocol::AwsJson10 => Protocol::AwsJson10,
        RuntimeProtocol::AwsJson11 => Protocol::AwsJson11,
        RuntimeProtocol::RpcV2Cbor => Protocol::RpcV2Cbor,
        RuntimeProtocol::AwsQuery => Protocol::AwsQuery,
        RuntimeProtocol::Ec2Query => Protocol::Ec2Query,
        RuntimeProtocol::RestJson1 => Protocol::RestJson1,
        RuntimeProtocol::RestXml => Protocol::RestXml,
    }
}

fn path_mode(mode: inventory_core::catalog::runtime::EndpointPathMode) -> PathMode {
    match mode {
        inventory_core::catalog::runtime::EndpointPathMode::Standard => PathMode::Standard,
        inventory_core::catalog::runtime::EndpointPathMode::S3 => PathMode::S3,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod retry_tests;
