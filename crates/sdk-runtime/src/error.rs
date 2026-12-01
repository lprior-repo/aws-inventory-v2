use std::fmt::Display;
use std::time::{Duration, SystemTime};

use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use aws_smithy_types::retry::{ErrorKind, ProvideErrorKind};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};

// Ensure SdkServiceError fits in clippy's result_large_err threshold (128 bytes).
// This is checked at compile time and will fail if the struct grows too large.
const _: () = assert!(std::mem::size_of::<SdkServiceError>() <= 128);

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
    InvalidConfig,
    RetryAfterRejected,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{message}")]
pub struct SdkServiceError {
    pub status: Option<StatusCode>,
    pub service_code: Option<String>,
    pub message: String,
    pub headers: Box<HeaderMap>,
    pub retry_after: Option<RetryAfter>,
    pub kind: SdkErrorKind,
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
            message: message.into(),
            headers: Box::new(headers),
            retry_after,
            kind,
        }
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
            message,
            headers: Box::new(HeaderMap::new()),
            retry_after,
            kind,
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
    E: ProvideErrorMetadata + ProvideErrorKind + Display,
{
    let service_code = error
        .as_service_error()
        .and_then(ProvideErrorMetadata::code)
        .map(str::to_owned);
    let message = match error
        .as_service_error()
        .and_then(|service_error| service_error.message())
    {
        Some(message) => message.to_owned(),
        None => error.to_string(),
    };
    let (status, headers) = match error.raw_response() {
        Some(response) => response_metadata(response),
        None => (None, HeaderMap::new()),
    };
    let mut mapped = SdkServiceError::new(status, service_code, message, headers);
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
    if matches!(error, SdkError::TimeoutError(_)) {
        mapped.kind = SdkErrorKind::Timeout;
    } else if matches!(error, SdkError::DispatchFailure(_)) {
        mapped.kind = SdkErrorKind::Transient;
    }
    mapped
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
        ) => return SdkErrorKind::Denied,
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
    if let Some(hint) = headers.get("x-amz-retry-after") {
        return Some(
            match hint.to_str().ok().and_then(|v| v.parse::<u64>().ok()) {
                Some(milliseconds) => retry_after_duration(Some(milliseconds)),
                None => RetryAfter::Invalid,
            },
        );
    }
    let header_value = headers.get(header::RETRY_AFTER)?;
    let text = match header_value.to_str() {
        Ok(value) => value,
        Err(_) => return Some(RetryAfter::Invalid),
    };
    if let Ok(seconds) = text.parse::<u64>() {
        return Some(retry_after_duration(seconds.checked_mul(1_000)));
    }
    let instant = match httpdate::parse_http_date(text) {
        Ok(value) => value,
        Err(_) => return Some(RetryAfter::Invalid),
    };
    let duration = match instant.duration_since(SystemTime::now()) {
        Ok(value) => value,
        Err(_) => Duration::ZERO,
    };
    Some(retry_after_duration(
        u64::try_from(duration.as_millis()).ok(),
    ))
}

fn retry_after_duration(milliseconds: Option<u64>) -> RetryAfter {
    match milliseconds {
        None => RetryAfter::Excessive,
        Some(milliseconds) if milliseconds > inventory_engine::limiter::MAX_RETRY_AFTER_MS => {
            RetryAfter::Excessive
        }
        Some(milliseconds) => RetryAfter::Delay(Duration::from_millis(milliseconds)),
    }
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

    use super::{SdkErrorKind, SdkServiceError};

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
}
