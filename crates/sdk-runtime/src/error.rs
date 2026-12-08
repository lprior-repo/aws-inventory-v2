use std::error::Error;
use std::fmt::Display;
use std::time::{Duration, SystemTime};

use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::error::display::DisplayErrorContext;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use aws_smithy_types::retry::{ErrorKind, ProvideErrorKind};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};

#[cfg(test)]
#[path = "error_regression_tests.rs"]
mod error_regression_tests;

// Ensure SdkServiceError fits in clippy's result_large_err threshold (128 bytes).
// This is checked at compile time and will fail if the struct grows too large.
const _: () = assert!(std::mem::size_of::<SdkServiceError>() <= 128);

/// Secret-free marker `inventory-aws` leaves on a redacted credential error when STS throttled
/// `AssumeRole` (or another credential-minting STS call). The raw provider error is not forwarded.
pub const CREDENTIAL_PROVIDER_THROTTLED: &str = "AWS credential provider was throttled";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SdkErrorKind {
    Throttled,
    Transient,
    Denied,
    UnsupportedType,
    EndpointAbsent,
    Permanent,
    Timeout,
    Cancelled,
    Exhausted,
    RetryExhausted(RetryKind),
    Prerequisite,
    InvalidConfig,
    RetryAfterRejected,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{message}")]
pub struct SdkServiceError {
    pub status: Option<StatusCode>,
    pub service_code: Option<String>,
    service_message: Option<Box<str>>,
    pub message: String,
    pub headers: Box<HeaderMap>,
    pub retry_after: Option<RetryAfter>,
    pub kind: SdkErrorKind,
    decode_ns: Option<u64>,
}

impl SdkServiceError {
    pub fn new(
        status: Option<StatusCode>,
        service_code: Option<String>,
        message: impl Into<String>,
        headers: HeaderMap,
    ) -> Self {
        let kind = classify(status, service_code.as_deref());
        let retry_after = match kind {
            SdkErrorKind::Throttled | SdkErrorKind::Transient | SdkErrorKind::Timeout => {
                retry_after_from_headers(&headers)
            }
            _ => None,
        };
        Self {
            status,
            service_code,
            service_message: None,
            message: message.into(),
            headers: Box::new(headers),
            retry_after,
            kind,
            decode_ns: None,
        }
    }

    pub fn service_message(&self) -> &str {
        self.service_message.as_deref().unwrap_or(&self.message)
    }

    pub fn decode_ns(&self) -> Option<u64> {
        self.decode_ns
    }

    pub fn with_decode_ns(mut self, decode_ns: Option<u64>) -> Self {
        self.decode_ns = decode_ns;
        self
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::from_api_error(ApiError::Permanent(message.into()))
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::from_api_error(ApiError::Permanent(message.into()))
    }

    pub fn from_api_error(error: ApiError) -> Self {
        let (kind, message, retry_after) = match error {
            ApiError::Throttled(message) => (SdkErrorKind::Throttled, message, None),
            ApiError::Transient(message) => (SdkErrorKind::Transient, message, None),
            ApiError::Denied(message) => (SdkErrorKind::Denied, message, None),
            ApiError::Permanent(message) => (SdkErrorKind::Permanent, message, None),
            ApiError::EndpointAbsent => (SdkErrorKind::EndpointAbsent, error.to_string(), None),
            ApiError::UnsupportedType(message) => (SdkErrorKind::UnsupportedType, message, None),
            ApiError::Timeout => (SdkErrorKind::Timeout, "API attempt timed out".into(), None),
            ApiError::Cancelled => (
                SdkErrorKind::Cancelled,
                "API execution cancelled".into(),
                None,
            ),
            ApiError::Exhausted(message) => (SdkErrorKind::Exhausted, message, None),
            ApiError::RetryExhausted { kind, message } => {
                (SdkErrorKind::RetryExhausted(kind), message, None)
            }
            ApiError::Prerequisite(message) => (SdkErrorKind::Prerequisite, message, None),
            ApiError::InvalidConfig(message) => (SdkErrorKind::InvalidConfig, message, None),
            ApiError::RetryAfterRejected(message) => {
                (SdkErrorKind::RetryAfterRejected, message, None)
            }
            ApiError::RetryAfter {
                kind,
                message,
                retry_after,
            } => (error_kind(kind), message, Some(retry_after)),
        };
        Self {
            status: None,
            service_code: None,
            service_message: None,
            message,
            headers: Box::new(HeaderMap::new()),
            retry_after,
            kind,
            decode_ns: None,
        }
    }

    pub fn from_record_error(error: inventory_core::record::RecordError) -> Self {
        Self::invalid_input(error.to_string())
    }

    pub fn into_api_error(self) -> ApiError {
        let Some(retry_after) = self.retry_after else {
            return match self.kind {
                SdkErrorKind::Throttled => ApiError::Throttled(self.message),
                SdkErrorKind::Transient => ApiError::Transient(self.message),
                SdkErrorKind::Denied => ApiError::Denied(self.message),
                SdkErrorKind::UnsupportedType => ApiError::UnsupportedType(self.message),
                SdkErrorKind::EndpointAbsent => ApiError::EndpointAbsent,
                SdkErrorKind::Timeout => ApiError::Timeout,
                SdkErrorKind::Cancelled => ApiError::Cancelled,
                SdkErrorKind::Permanent => ApiError::Permanent(self.message),
                SdkErrorKind::Exhausted => ApiError::Exhausted(self.message),
                SdkErrorKind::RetryExhausted(kind) => ApiError::RetryExhausted {
                    kind,
                    message: self.message,
                },
                SdkErrorKind::Prerequisite => ApiError::Prerequisite(self.message),
                SdkErrorKind::InvalidConfig => ApiError::InvalidConfig(self.message),
                SdkErrorKind::RetryAfterRejected => ApiError::RetryAfterRejected(self.message),
            };
        };
        ApiError::RetryAfter {
            kind: match self.kind {
                SdkErrorKind::Throttled => RetryKind::Throttled,
                SdkErrorKind::Timeout => RetryKind::Timeout,
                _ => RetryKind::Transient,
            },
            message: self.message,
            retry_after,
        }
    }
}

impl From<ApiError> for SdkServiceError {
    fn from(error: ApiError) -> Self {
        Self::from_api_error(error)
    }
}

impl From<inventory_core::record::RecordError> for SdkServiceError {
    fn from(error: inventory_core::record::RecordError) -> Self {
        Self::from_record_error(error)
    }
}

pub fn map_sdk_error<E>(error: &SdkError<E, HttpResponse>) -> SdkServiceError
where
    E: ProvideErrorMetadata + ProvideErrorKind + Display + Error + Send + Sync + 'static,
{
    let (service_code, mut service_message, raw) = service_metadata(error);
    let (status, headers) = match error.raw_response() {
        Some(response) => response_metadata(response),
        None => (None, HeaderMap::new()),
    };
    let message = if service_code.is_some() {
        String::new()
    } else {
        service_message
            .take()
            .or_else(|| sdk_error_detail(error))
            .unwrap_or_else(|| fallback_status_message(status, error.to_string()))
    };
    let mut mapped = SdkServiceError::new(status, service_code, message, headers);
    apply_error_kind(error, &mut mapped);
    if let Some(code) = mapped.service_code.as_deref() {
        mapped.message = aws_service_error_message(mapped.kind, code, service_message.as_deref());
        mapped.service_message = service_message.map(String::into_boxed_str);
    }
    if let SdkError::ResponseError(_) = error
        && mapped.kind != SdkErrorKind::UnsupportedType
    {
        mapped.message = response_error_message(status, raw.as_ref(), mapped.message);
    }
    mapped
}

struct RawErrorMetadata {
    code: Option<String>,
    message: Option<String>,
    is_json_object: bool,
}

fn service_metadata<E>(
    error: &SdkError<E, HttpResponse>,
) -> (Option<String>, Option<String>, Option<RawErrorMetadata>)
where
    E: ProvideErrorMetadata,
{
    let mut raw = raw_error_metadata(error);
    let code = match error
        .as_service_error()
        .and_then(ProvideErrorMetadata::code)
    {
        Some(code) => Some(code.to_owned()),
        None => raw.as_mut().and_then(|metadata| metadata.code.take()),
    };
    let message = match error
        .as_service_error()
        .and_then(|service_error| service_error.message())
    {
        Some(message) => Some(message.to_owned()),
        None => raw.as_mut().and_then(|metadata| metadata.message.take()),
    };
    (code, message, raw)
}

fn raw_error_metadata<E>(error: &SdkError<E, HttpResponse>) -> Option<RawErrorMetadata> {
    let response = error.raw_response()?;
    let body = response.body().bytes()?;
    let status = response.status().as_u16();
    let parsed = serde_json::from_slice::<serde_json::Value>(body);
    let object = match parsed {
        Ok(serde_json::Value::Object(object)) => object,
        Ok(_) | Err(_) => {
            let route_error = unmodeled_route_error(status, body.trim_ascii());
            return Some(RawErrorMetadata {
                code: route_error.map(|(code, _)| code.to_owned()),
                message: route_error.map(|(_, message)| message.to_owned()),
                is_json_object: false,
            });
        }
    };
    let message = json_error_field(&object, &["message", "Message"]);
    let code = json_error_field(&object, &["__type", "code", "Code"]).or_else(|| {
        // Some REST gateways return only a message, without a modeled error code.
        // Require the exact envelope and signature so a resource 404 stays an error.
        if object.len() != 1 {
            return None;
        }
        let message = object.get("message")?.as_str()?;
        unmodeled_route_error(status, message.as_bytes()).map(|(code, _)| code.to_owned())
    });
    Some(RawErrorMetadata {
        code,
        message,
        is_json_object: true,
    })
}

fn unmodeled_route_error(status: u16, body: &[u8]) -> Option<(&'static str, &'static str)> {
    // AWS sometimes answers JSON APIs with an XML marker or plain text when
    // the operation has not been deployed to the endpoint. A bare 404 is not
    // enough: it can also mean that a particular resource was not found.
    match (status, body) {
        (404, b"<UnknownOperationException/>") => {
            Some(("UnknownOperationException", "Unknown Operation"))
        }
        (400 | 404, b"Unknown Operation") => Some(("UnknownOperation", "Unknown Operation")),
        (404, b"No method found matching route.") => {
            Some(("UnknownOperation", "No method found matching route."))
        }
        _ => None,
    }
}

fn json_error_field(
    object: &serde_json::Map<String, serde_json::Value>,
    names: &[&str],
) -> Option<String> {
    names
        .iter()
        .find_map(|name| object.get(*name).and_then(serde_json::Value::as_str))
        .map(str::to_owned)
}

fn aws_service_error_message(kind: SdkErrorKind, code: &str, message: Option<&str>) -> String {
    let class = match normalized_code(code) {
        "ExpiredToken" | "ExpiredTokenException" | "TokenExpired" => "ExpiredToken",
        "ExpiredSignature" => "ExpiredSignature",
        _ => match kind {
            SdkErrorKind::Throttled => "Throttle",
            SdkErrorKind::Transient => "Retryable",
            SdkErrorKind::Denied => "AccessDenied",
            SdkErrorKind::UnsupportedType => "NotSupported",
            _ => "Fatal",
        },
    };
    match message.filter(|message| !message.is_empty()) {
        Some(message) => format!("AWS service failure: {class} ({code}): {message}"),
        None => format!("AWS service failure: {class} ({code})"),
    }
}

fn response_error_message(
    status: Option<StatusCode>,
    raw: Option<&RawErrorMetadata>,
    detail: String,
) -> String {
    if status.is_some_and(|status| status.is_client_error())
        && raw.is_some_and(|metadata| !metadata.is_json_object)
    {
        return match status {
            Some(status) => {
                format!("HTTP {status}: invalid response: service error JSON is not an object")
            }
            None => "invalid response: service error JSON is not an object".to_owned(),
        };
    }
    format!("response decode failure: {detail}")
}

fn apply_error_kind<E>(error: &SdkError<E, HttpResponse>, mapped: &mut SdkServiceError)
where
    E: ProvideErrorKind + Error + 'static,
{
    let modeled = error
        .as_service_error()
        .and_then(ProvideErrorKind::retryable_error_kind);
    if modeled == Some(ErrorKind::ThrottlingError) {
        mapped.kind = SdkErrorKind::Throttled;
        mapped.retry_after = retry_after_from_headers(&mapped.headers);
    } else if mapped.kind == SdkErrorKind::Permanent
        && matches!(
            modeled,
            Some(ErrorKind::ServerError | ErrorKind::TransientError)
        )
    {
        mapped.kind = SdkErrorKind::Transient;
        mapped.retry_after = retry_after_from_headers(&mapped.headers);
    }
    match error {
        SdkError::TimeoutError(_) => mapped.kind = SdkErrorKind::Timeout,
        SdkError::ConstructionFailure(_) => {
            if let Some(kind) = error.source().and_then(credential_failure_kind) {
                mapped.kind = kind;
            }
        }
        SdkError::DispatchFailure(failure) => {
            mapped.kind = dispatch_failure_kind(failure);
            mapped.retry_after = match mapped.kind {
                SdkErrorKind::Transient | SdkErrorKind::Timeout => {
                    retry_after_from_headers(&mapped.headers)
                }
                _ => None,
            };
        }
        _ => {}
    }
}

fn sdk_error_detail<E>(error: &SdkError<E, HttpResponse>) -> Option<String>
where
    E: Display + Error + 'static,
{
    match error {
        SdkError::DispatchFailure(_)
        | SdkError::TimeoutError(_)
        | SdkError::ResponseError(_)
        | SdkError::ConstructionFailure(_) => Some(DisplayErrorContext(error).to_string()),
        _ => None,
    }
}

fn dispatch_failure_kind(
    failure: &aws_smithy_runtime_api::client::result::DispatchFailure,
) -> SdkErrorKind {
    let Some(connector) = failure.as_connector_error() else {
        return SdkErrorKind::Transient;
    };
    if connector.source().is_some_and(|source| {
        source
            .downcast_ref::<crate::BodyLimitError>()
            .is_some_and(|error| matches!(error, crate::BodyLimitError::TooLarge { .. }))
    }) {
        return SdkErrorKind::Permanent;
    }
    if connector.is_timeout() {
        return SdkErrorKind::Timeout;
    }
    if connector.source().is_some_and(is_name_resolution_error) {
        return SdkErrorKind::EndpointAbsent;
    }
    if connector.is_user() {
        return SdkErrorKind::Permanent;
    }
    SdkErrorKind::Transient
}

fn is_name_resolution_error(source: &(dyn Error + 'static)) -> bool {
    std::iter::successors(Some(source), |&cause| cause.source()).any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
            || is_name_resolution_message(&cause.to_string())
    })
}

fn is_name_resolution_message(message: &str) -> bool {
    let normalized = message.to_ascii_lowercase();
    normalized.contains("nxdomain")
        || normalized.contains("name or service not known")
        || normalized.contains("nodename nor servname")
        || normalized.contains("no address associated with hostname")
        || normalized.contains("no such host")
        || normalized.contains("eai_noname")
}

fn credential_failure_kind(source: &(dyn Error + 'static)) -> Option<SdkErrorKind> {
    use aws_credential_types::provider::error::CredentialsError;

    match source.downcast_ref::<CredentialsError>()? {
        CredentialsError::ProviderError(_) if credential_provider_throttled(source) => {
            Some(SdkErrorKind::Throttled)
        }
        CredentialsError::ProviderError(_) => Some(SdkErrorKind::Transient),
        CredentialsError::ProviderTimedOut(_) => Some(SdkErrorKind::Timeout),
        CredentialsError::CredentialsNotLoaded(_)
        | CredentialsError::InvalidConfiguration(_)
        | CredentialsError::Unhandled(_) => Some(SdkErrorKind::Permanent),
        _ => Some(SdkErrorKind::Permanent),
    }
}

fn credential_provider_throttled(error: &(dyn Error + 'static)) -> bool {
    let mut current = Some(error);
    while let Some(cause) = current {
        if cause.to_string() == CREDENTIAL_PROVIDER_THROTTLED {
            return true;
        }
        current = cause.source();
    }
    false
}

/// Converts an integer to `f64` only when `f64` represents it exactly.
pub fn exact_f64(value: i64) -> Option<f64> {
    if !fits_significand(value, f64::MANTISSA_DIGITS) {
        return None;
    }
    let high = i32::try_from(value >> 32).ok()?;
    let low = u32::try_from(value & 0xffff_ffff).ok()?;
    Some(f64::from(high).mul_add(4_294_967_296.0, f64::from(low)))
}

/// Converts an integer to `f32` only when `f32` represents it exactly.
pub fn exact_f32(value: i64) -> Option<f32> {
    if !fits_significand(value, f32::MANTISSA_DIGITS) {
        return None;
    }
    exact_f64(value).and_then(narrow_f32)
}

/// True when the magnitude's odd part needs at most `digits` binary digits,
/// i.e. the integer is exactly representable with a `digits`-bit significand.
fn fits_significand(value: i64, digits: u32) -> bool {
    let magnitude = value.unsigned_abs();
    magnitude
        .checked_shr(magnitude.trailing_zeros())
        .is_none_or(|odd| odd >> digits == 0)
}

/// Narrows a finite `f64` only when the value is representable as `f32`.
pub fn narrow_f32(value: f64) -> Option<f32> {
    if !value.is_finite() || value < f64::from(f32::MIN) || value > f64::from(f32::MAX) {
        return None;
    }
    let bits = value.to_bits();
    let sign = u32::try_from(bits >> 63).ok()?.checked_shl(31)?;
    let exponent_bits = u32::try_from((bits >> 52) & 0x7ff).ok()?;
    if exponent_bits == 0 {
        return Some(f32::from_bits(sign));
    }
    let exponent = i32::try_from(exponent_bits).ok()?.checked_sub(1023)?;
    if exponent < -150 {
        return Some(f32::from_bits(sign));
    }
    let significand = (1_u64 << 52) | (bits & ((1_u64 << 52) - 1));
    if exponent < -126 {
        let shift = u32::try_from(exponent.checked_neg()?.checked_sub(97)?).ok()?;
        let rounded = round_shift_right_even(significand, shift)?;
        return Some(f32::from_bits(sign | u32::try_from(rounded).ok()?));
    }
    let rounded = round_shift_right_even(significand, 29)?;
    let (exponent, significand) = if rounded == (1_u64 << 24) {
        (exponent.checked_add(1)?, 1_u64 << 23)
    } else {
        (exponent, rounded)
    };
    if exponent > 127 {
        return None;
    }
    let biased_exponent = u32::try_from(exponent.checked_add(127)?).ok()?;
    let exponent_bits = biased_exponent.checked_shl(23)?;
    let fraction_bits = u32::try_from(significand.checked_sub(1_u64 << 23)?).ok()?;
    Some(f32::from_bits(sign | exponent_bits | fraction_bits))
}

fn round_shift_right_even(value: u64, shift: u32) -> Option<u64> {
    let mask = 1_u64.checked_shl(shift)?.checked_sub(1)?;
    let halfway = 1_u64.checked_shl(shift.checked_sub(1)?)?;
    let truncated = value.checked_shr(shift)?;
    let remainder = value & mask;
    if remainder > halfway || (remainder == halfway && truncated & 1 == 1) {
        truncated.checked_add(1)
    } else {
        Some(truncated)
    }
}

pub fn header_body_codes_disagree(error: &SdkServiceError) -> bool {
    let Some(body_code) = error.service_code.as_deref() else {
        return false;
    };
    ["x-amzn-errortype", "x-amz-errortype"]
        .into_iter()
        .filter_map(|name| {
            error
                .headers
                .get(name)
                .and_then(|value| value.to_str().ok())
        })
        .map(normalized_code)
        .any(|header_code| header_code != normalized_code(body_code))
}

fn response_metadata(response: &HttpResponse) -> (Option<StatusCode>, HeaderMap) {
    let status = StatusCode::from_u16(u16::from(response.status())).ok();
    let mut headers = HeaderMap::new();
    response.headers().iter_bytes().for_each(|(name, value)| {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_bytes(value),
        ) {
            headers.append(name, value);
        }
    });
    (status, headers)
}

fn fallback_status_message(status: Option<StatusCode>, fallback: String) -> String {
    match status {
        Some(status) => match status.canonical_reason() {
            Some(reason) => format!("HTTP {} {reason}", status.as_u16()),
            None => format!("HTTP {}", status.as_u16()),
        },
        None => fallback,
    }
}

fn classify(status: Option<StatusCode>, code: Option<&str>) -> SdkErrorKind {
    use aws_runtime::retries::classifiers::{THROTTLING_ERRORS, TRANSIENT_ERRORS};
    let code = code.map(normalized_code);
    if status == Some(StatusCode::TOO_MANY_REQUESTS)
        || code.is_some_and(|code| code == "TooManyRequests" || THROTTLING_ERRORS.contains(&code))
    {
        return SdkErrorKind::Throttled;
    }
    if status == Some(StatusCode::SERVICE_UNAVAILABLE) {
        return SdkErrorKind::Transient;
    }
    if matches!(
        status,
        Some(StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT)
    ) {
        return SdkErrorKind::Timeout;
    }
    if status == Some(StatusCode::NOT_IMPLEMENTED) {
        return SdkErrorKind::UnsupportedType;
    }
    match code {
        Some(
            "AccessDenied"
            | "AccessDeniedException"
            | "Unauthorized"
            | "UnauthorizedOperation"
            | "UnauthorizedException"
            | "UnrecognizedClient"
            | "UnrecognizedClientException"
            | "InvalidClientTokenId",
        ) => {
            return if status.is_some_and(|status| status.is_server_error()) {
                SdkErrorKind::Transient
            } else {
                SdkErrorKind::Denied
            };
        }
        Some("AmbiguousService") => return SdkErrorKind::Permanent,
        Some(
            "InvalidAction"
            | "NotImplemented"
            | "NotSupported"
            | "UnsupportedOperation"
            | "UnsupportedOperationException"
            | "UnknownOperation"
            | "UnknownOperationException"
            | "UnknownOperationError"
            | "UnknownService"
            | "UnknownEndpoint",
        ) => return SdkErrorKind::UnsupportedType,
        Some("ExpiredToken" | "ExpiredTokenException" | "TokenExpired" | "ExpiredSignature") => {
            return SdkErrorKind::Transient;
        }
        Some(code) if TRANSIENT_ERRORS.contains(&code) => return SdkErrorKind::Transient,
        _ => {}
    }
    match status {
        Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => SdkErrorKind::Denied,
        Some(StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT) => SdkErrorKind::Timeout,
        Some(StatusCode::NOT_IMPLEMENTED) => SdkErrorKind::UnsupportedType,
        Some(value) if value.is_server_error() => SdkErrorKind::Transient,
        Some(value) if value.is_client_error() => SdkErrorKind::Permanent,
        _ => SdkErrorKind::Permanent,
    }
}

fn retry_after_from_headers(headers: &HeaderMap) -> Option<RetryAfter> {
    let amz_milliseconds = headers
        .get("x-amz-retry-after")
        .and_then(|hint| hint.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(milliseconds) = amz_milliseconds {
        return Some(retry_after_duration(milliseconds));
    }
    let text = headers.get(header::RETRY_AFTER)?.to_str().ok()?;
    if let Ok(seconds) = text.parse::<u64>() {
        return Some(retry_after_duration(seconds.saturating_mul(1_000)));
    }
    let instant = httpdate::parse_http_date(text).ok()?;
    let duration = match instant.duration_since(SystemTime::now()) {
        Ok(value) => value,
        Err(_) => Duration::ZERO,
    };
    let milliseconds = duration
        .as_millis()
        .min(u128::from(inventory_engine::limiter::MAX_RETRY_AFTER_MS));
    Some(retry_after_duration(u64::try_from(milliseconds).ok()?))
}

fn retry_after_duration(milliseconds: u64) -> RetryAfter {
    RetryAfter::Delay(Duration::from_millis(
        milliseconds.min(inventory_engine::limiter::MAX_RETRY_AFTER_MS),
    ))
}

fn normalized_code(code: &str) -> &str {
    let name = match code.rsplit('#').next() {
        Some(n) => n,
        None => code,
    };
    match name.split([':', ',', ';']).next() {
        Some(normalized) => normalized.trim(),
        None => code.trim(),
    }
}

fn error_kind(kind: RetryKind) -> SdkErrorKind {
    match kind {
        RetryKind::Throttled => SdkErrorKind::Throttled,
        RetryKind::Transient => SdkErrorKind::Transient,
        RetryKind::Timeout => SdkErrorKind::Timeout,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use http::{HeaderValue, header::RETRY_AFTER};
    use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};

    use super::{SdkErrorKind, SdkServiceError, exact_f32, exact_f64};

    #[test]
    fn given_integers_when_converted_then_only_exact_f64_values_are_returned() {
        let limit = 1_i64 << 53;
        assert_eq!(exact_f64(1), Some(1.0));
        assert_eq!(exact_f64(-7), Some(-7.0));
        assert_eq!(exact_f64(0), Some(0.0));
        assert_eq!(exact_f64(limit), Some(9_007_199_254_740_992.0));
        assert_eq!(exact_f64(-limit), Some(-9_007_199_254_740_992.0));
        assert_eq!(exact_f64(limit - 1), Some(9_007_199_254_740_991.0));
        assert_eq!(exact_f64(limit + 1), None);
        assert_eq!(exact_f64(-limit - 1), None);
        assert_eq!(exact_f64(limit + 2), Some(9_007_199_254_740_994.0));
        assert_eq!(exact_f64(i64::MIN), Some(-9_223_372_036_854_775_808.0));
        assert_eq!(exact_f64(i64::MAX), None);
        assert_eq!(exact_f64((1_i64 << 40) + 3), Some(1_099_511_627_779.0));
        assert_eq!(exact_f64(1_i64 << 62), Some(4_611_686_018_427_387_904.0));
    }

    #[test]
    fn given_integers_when_converted_then_only_exact_f32_values_are_returned() {
        let limit = 1_i64 << 24;
        assert_eq!(exact_f32(1), Some(1.0));
        assert_eq!(exact_f32(-3), Some(-3.0));
        assert_eq!(exact_f32(limit), Some(16_777_216.0));
        assert_eq!(exact_f32(limit + 1), None);
        assert_eq!(exact_f32(-limit - 1), None);
        assert_eq!(exact_f32(limit + 2), Some(16_777_218.0));
        assert_eq!(exact_f32(i64::MIN), Some(-9_223_372_036_854_775_808.0));
        assert_eq!(exact_f32(i64::MAX), None);
    }

    #[derive(Debug)]
    struct TestModeledError;

    impl std::fmt::Display for TestModeledError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("test modeled error")
        }
    }

    impl std::error::Error for TestModeledError {}

    impl aws_smithy_types::error::metadata::ProvideErrorMetadata for TestModeledError {
        fn meta(&self) -> &aws_smithy_types::error::metadata::ErrorMetadata {
            &aws_smithy_types::error::metadata::EMPTY_ERROR_METADATA
        }
    }

    impl aws_smithy_types::retry::ProvideErrorKind for TestModeledError {
        fn retryable_error_kind(&self) -> Option<aws_smithy_types::retry::ErrorKind> {
            None
        }

        fn code(&self) -> Option<&str> {
            None
        }
    }

    #[test]
    fn sdk_codes_distinguish_throttling_denial_and_unsupported_from_bad_input() {
        use http::StatusCode;
        for (code, expected) in [
            ("SlowDown", SdkErrorKind::Throttled),
            ("RequestLimitExceeded", SdkErrorKind::Throttled),
            ("TooManyTags", SdkErrorKind::Permanent),
            (
                "aws#AccessDeniedException:httpStatusCode=400",
                SdkErrorKind::Denied,
            ),
            ("UnknownOperationException", SdkErrorKind::UnsupportedType),
        ] {
            assert_eq!(
                super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
                expected
            );
        }
        let mut headers = http::HeaderMap::new();
        headers.insert("x-amz-retry-after", HeaderValue::from_static("125"));
        let error = SdkServiceError::new(
            Some(StatusCode::BAD_REQUEST),
            Some("SlowDown".into()),
            "busy",
            headers,
        );
        assert_eq!(
            error.retry_after,
            Some(RetryAfter::Delay(Duration::from_millis(125)))
        );
    }

    #[test]
    fn known_absent_endpoint_is_not_retried_as_transient() {
        let error = SdkServiceError::from_api_error(ApiError::EndpointAbsent);
        assert_eq!(error.retry_after, None);
        assert_eq!(error.into_api_error(), ApiError::EndpointAbsent);
    }

    #[test]
    fn retry_after_and_transient_classification_survive_error_mapping() {
        let mut headers = http::HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static("2"));
        let error = SdkServiceError::new(
            Some(http::StatusCode::SERVICE_UNAVAILABLE),
            None,
            "service unavailable",
            headers,
        );

        assert_eq!(error.kind, SdkErrorKind::Transient);
        assert_eq!(
            error.retry_after,
            Some(RetryAfter::Delay(Duration::from_secs(2)))
        );
        assert_eq!(
            error.into_api_error(),
            ApiError::RetryAfter {
                kind: RetryKind::Transient,
                message: "service unavailable".to_owned(),
                retry_after: RetryAfter::Delay(Duration::from_secs(2)),
            }
        );
    }
    #[test]
    fn retry_table_classifies_all_sdk_retry_codes_and_http_statuses() {
        use aws_runtime::retries::classifiers::{THROTTLING_ERRORS, TRANSIENT_ERRORS};
        use http::StatusCode;

        for code in THROTTLING_ERRORS {
            assert_eq!(
                super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
                SdkErrorKind::Throttled,
                "{code}"
            );
        }
        for code in TRANSIENT_ERRORS {
            assert_eq!(
                super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
                SdkErrorKind::Transient,
                "{code}"
            );
        }
        for (status, expected) in [
            (StatusCode::BAD_GATEWAY, SdkErrorKind::Transient),
            (StatusCode::SERVICE_UNAVAILABLE, SdkErrorKind::Transient),
            (StatusCode::GATEWAY_TIMEOUT, SdkErrorKind::Timeout),
            (StatusCode::TOO_MANY_REQUESTS, SdkErrorKind::Throttled),
        ] {
            assert_eq!(super::classify(Some(status), None), expected);
        }
    }

    #[test]
    fn deterministic_codes_and_code_free_statuses_keep_terminal_classes() {
        use http::StatusCode;

        for (code, expected) in [
            ("UnrecognizedClientException", SdkErrorKind::Denied),
            ("OptInRequired", SdkErrorKind::Permanent),
            ("InvalidAction", SdkErrorKind::UnsupportedType),
            ("ValidationException", SdkErrorKind::Permanent),
        ] {
            assert_eq!(
                super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
                expected,
                "{code}"
            );
        }
        assert_eq!(
            super::classify(
                Some(StatusCode::INTERNAL_SERVER_ERROR),
                Some("AmbiguousService")
            ),
            SdkErrorKind::Permanent
        );
        assert_eq!(
            super::classify(Some(StatusCode::NOT_FOUND), None),
            SdkErrorKind::Permanent
        );
        assert_eq!(
            super::classify(Some(StatusCode::FORBIDDEN), None),
            SdkErrorKind::Denied
        );
        for code in ["ExpiredToken", "ExpiredSignature"] {
            assert_eq!(
                super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
                SdkErrorKind::Transient,
                "{code}"
            );
        }
    }

    #[test]
    fn retry_after_is_retained_when_mapping_raw_sdk_responses()
    -> Result<(), Box<dyn std::error::Error>> {
        use aws_smithy_runtime_api::client::{orchestrator::HttpResponse, result::SdkError};
        use aws_smithy_runtime_api::http::StatusCode as RuntimeStatusCode;
        use aws_smithy_types::body::SdkBody;
        use http::StatusCode;

        for (status, kind) in [
            (StatusCode::TOO_MANY_REQUESTS, SdkErrorKind::Throttled),
            (StatusCode::SERVICE_UNAVAILABLE, SdkErrorKind::Transient),
        ] {
            let mut response = HttpResponse::new(
                RuntimeStatusCode::try_from(status.as_u16())?,
                SdkBody::empty(),
            );
            response.headers_mut().try_insert("retry-after", "2")?;
            let error = SdkError::<TestModeledError, HttpResponse>::service_error(
                TestModeledError,
                response,
            );
            let mapped = super::map_sdk_error(&error);
            assert_eq!(mapped.kind, kind);
            assert_eq!(
                mapped.retry_after,
                Some(RetryAfter::Delay(Duration::from_secs(2)))
            );
        }
        Ok(())
    }

    #[test]
    fn sdk_response_errors_mark_operator_detail_as_decode_class()
    -> Result<(), Box<dyn std::error::Error>> {
        use aws_smithy_runtime_api::client::{orchestrator::HttpResponse, result::SdkError};
        use aws_smithy_runtime_api::http::StatusCode;
        use aws_smithy_types::body::SdkBody;

        let response = HttpResponse::new(StatusCode::try_from(200_u16)?, SdkBody::empty());
        let error = SdkError::<TestModeledError, HttpResponse>::response_error(
            std::io::Error::other("invalid response"),
            response,
        );
        let mapped = super::map_sdk_error(&error);
        assert_eq!(mapped.kind, SdkErrorKind::Permanent);
        assert!(mapped.message.starts_with("response decode failure:"));
        assert!(mapped.message.contains("invalid response"));
        Ok(())
    }

    #[test]
    fn narrow_f32_accepts_finite_representable_values_only() {
        assert_eq!(super::narrow_f32(1.25), Some(1.25_f32));
        assert_eq!(super::narrow_f32(f64::from(f32::MIN)), Some(f32::MIN));
        assert_eq!(super::narrow_f32(f64::from(f32::MAX)), Some(f32::MAX));
        assert_eq!(super::narrow_f32(f64::from(f32::MAX) * 2.0), None);
        assert_eq!(super::narrow_f32(f64::INFINITY), None);
        assert_eq!(super::narrow_f32(f64::NAN), None);
        let minimum_subnormal = f32::from_bits(1);
        assert_eq!(
            super::narrow_f32(f64::from(minimum_subnormal)),
            Some(minimum_subnormal)
        );
        assert_eq!(
            super::narrow_f32(f64::from(minimum_subnormal) / 2.0).map(f32::to_bits),
            Some(0.0_f32.to_bits())
        );
        assert_eq!(
            super::narrow_f32(-f64::from(minimum_subnormal) / 2.0).map(f32::to_bits),
            Some((-0.0_f32).to_bits())
        );
        assert_eq!(
            super::narrow_f32(1.0 + 0.000000059604644775390625),
            Some(1.0)
        );
    }
    #[test]
    fn credential_provider_throttle_is_not_a_generic_transient_failure() {
        use aws_credential_types::provider::error::CredentialsError;
        use aws_smithy_runtime_api::client::{orchestrator::HttpResponse, result::SdkError};

        let throttled = CredentialsError::provider_error(std::io::Error::other(
            super::CREDENTIAL_PROVIDER_THROTTLED,
        ));
        let refresh = CredentialsError::provider_error(std::io::Error::other("refresh failed"));
        let throttled = SdkError::<TestModeledError, HttpResponse>::construction_failure(throttled);
        let refresh = SdkError::<TestModeledError, HttpResponse>::construction_failure(refresh);
        let throttled = super::map_sdk_error(&throttled);
        let refresh = super::map_sdk_error(&refresh);
        assert_eq!(throttled.kind, SdkErrorKind::Throttled);
        assert!(matches!(throttled.into_api_error(), ApiError::Throttled(_)));
        assert_eq!(refresh.kind, SdkErrorKind::Transient);
        assert!(matches!(refresh.into_api_error(), ApiError::Transient(_)));
    }

    #[test]
    fn credential_provider_failures_keep_retryable_and_permanent_distinctions() {
        use aws_credential_types::provider::error::CredentialsError;
        use aws_smithy_runtime_api::client::{orchestrator::HttpResponse, result::SdkError};

        let transient = CredentialsError::provider_error(std::io::Error::other("refresh failed"));
        let absent = CredentialsError::not_loaded_no_source();
        assert_eq!(
            super::credential_failure_kind(&transient),
            Some(SdkErrorKind::Transient)
        );
        assert_eq!(
            super::credential_failure_kind(&absent),
            Some(SdkErrorKind::Permanent)
        );
        let transient_error =
            SdkError::<TestModeledError, HttpResponse>::construction_failure(transient);
        let absent_error = SdkError::<TestModeledError, HttpResponse>::construction_failure(absent);
        assert_eq!(
            super::map_sdk_error(&transient_error).kind,
            SdkErrorKind::Transient
        );
        assert_eq!(
            super::map_sdk_error(&absent_error).kind,
            SdkErrorKind::Permanent
        );
    }
    #[test]
    fn code_free_status_fallback_preserves_http_reason_text() {
        assert_eq!(
            super::fallback_status_message(Some(http::StatusCode::NOT_FOUND), "fallback".into()),
            "HTTP 404 Not Found"
        );
        assert_eq!(
            super::fallback_status_message(None, "fallback".into()),
            "fallback"
        );
    }
}
