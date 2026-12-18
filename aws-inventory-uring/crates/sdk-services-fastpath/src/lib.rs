#![forbid(unsafe_code)]
#![deny(unused_must_use)]

pub mod context;
pub mod dispatch;
pub mod generated_dispatch;

use std::time::Duration;

use aws_wire::error::{
    AwsProtocol, WireError, WireErrorKind, classify_http_error, normalized_code,
};
use http::{HeaderMap, StatusCode, Version};

pub use context::{DEFAULT_MAX_BODY_BYTES, DEFAULT_TIMEOUT, FastContext, FastContextOptions};
pub use dispatch::{HotPathOp, InvokeFuture, WireProtocol, hot_path_operations, invoke, supports};

pub const FIELD_REGISTRY_DIGEST: [u8; 32] = [
    0xe6, 0xb5, 0x1e, 0x25, 0x16, 0x96, 0x86, 0x73, 0x6b, 0x51, 0xe8, 0x37, 0x1d, 0x52, 0xdb, 0xaa,
    0x0b, 0x71, 0x9c, 0x7d, 0x7f, 0x32, 0xf8, 0xa2, 0xa1, 0xcf, 0xb7, 0x35, 0xad, 0x1c, 0xb3, 0x85,
];

pub const CREDENTIAL_PROVIDER_THROTTLED: &str = aws_wire::error::CREDENTIAL_PROVIDER_THROTTLED;

pub const MAX_RETRY_AFTER_MS: u64 = aws_wire::error::MAX_RETRY_AFTER_MS;

pub type Record = serde_json::Value;

pub type Value = serde_json::Value;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FastPage {
    pub record: Record,
    pub headers: HeaderMap,
    pub http_version: Option<Version>,
    decode_ns: Option<u64>,
}

impl FastPage {
    pub fn new(record: Record, headers: HeaderMap, http_version: Option<Version>) -> Self {
        Self {
            record,
            headers,
            http_version,
            decode_ns: None,
        }
    }

    pub fn decode_ns(&self) -> Option<u64> {
        self.decode_ns
    }

    pub fn with_decode_ns(mut self, decode_ns: Option<u64>) -> Self {
        self.decode_ns = decode_ns;
        self
    }
}

pub type Page = FastPage;

pub type Context = FastContext;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryKind {
    Throttled,
    Transient,
    Timeout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryAfter {
    Delay(Duration),
}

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

impl From<WireErrorKind> for SdkErrorKind {
    fn from(kind: WireErrorKind) -> Self {
        match kind {
            WireErrorKind::Throttled => Self::Throttled,
            WireErrorKind::Transient => Self::Transient,
            WireErrorKind::Denied => Self::Denied,
            WireErrorKind::UnsupportedType => Self::UnsupportedType,
            WireErrorKind::EndpointAbsent => Self::EndpointAbsent,
            WireErrorKind::Timeout => Self::Timeout,
            WireErrorKind::Cancelled => Self::Cancelled,
            WireErrorKind::Permanent => Self::Permanent,
            WireErrorKind::InvalidConfig => Self::InvalidConfig,
        }
    }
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

const _: () = assert!(std::mem::size_of::<SdkServiceError>() <= 128);

impl SdkServiceError {
    pub fn new(
        status: Option<StatusCode>,
        service_code: Option<String>,
        message: impl Into<String>,
        headers: HeaderMap,
    ) -> Self {
        let kind = aws_wire::error::classify_status_and_code(
            status.map(|code| code.as_u16()),
            service_code.as_deref(),
        )
        .into();
        Self {
            status,
            service_code,
            service_message: None,
            message: message.into(),
            headers: Box::new(headers),
            retry_after: None,
            kind,
            decode_ns: None,
        }
    }

    pub fn from_http_response(
        status: StatusCode,
        headers: HeaderMap,
        body: &[u8],
        protocol: AwsProtocol,
    ) -> Self {
        let pairs: Vec<(&str, &str)> = headers
            .iter()
            .filter_map(|(k, v)| Some((k.as_str(), v.to_str().ok()?)))
            .collect();
        let wire_err = classify_http_error(status.as_u16(), pairs, body, protocol);
        Self::from_wire_error_with_headers(wire_err, headers)
    }

    pub fn from_wire_error(error: WireError) -> Self {
        Self::from_wire_error_with_headers(error, HeaderMap::new())
    }

    pub fn from_wire_error_with_headers(error: WireError, headers: HeaderMap) -> Self {
        let status = error
            .status
            .and_then(|code| StatusCode::from_u16(code).ok());
        let raw_service_msg = error.service_message().to_owned();
        let service_message = if raw_service_msg == error.message.as_ref() {
            None
        } else {
            Some(raw_service_msg.into_boxed_str())
        };
        Self {
            status,
            service_code: error.service_code.map(String::from),
            service_message,
            message: String::from(error.message),
            headers: Box::new(headers),
            retry_after: error.retry_after.map(RetryAfter::Delay),
            kind: SdkErrorKind::from(error.kind),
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
        Self::with_kind(SdkErrorKind::Permanent, message.into())
    }

    pub fn invalid_config(message: impl Into<String>) -> Self {
        Self::with_kind(SdkErrorKind::InvalidConfig, message.into())
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::with_kind(SdkErrorKind::Permanent, message.into())
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::with_kind(SdkErrorKind::Timeout, message.into())
    }

    pub fn cancelled() -> Self {
        Self::with_kind(SdkErrorKind::Cancelled, "API execution cancelled".into())
    }

    pub fn endpoint_absent(message: impl Into<String>) -> Self {
        Self::with_kind(SdkErrorKind::EndpointAbsent, message.into())
    }

    fn with_kind(kind: SdkErrorKind, message: String) -> Self {
        Self {
            status: None,
            service_code: None,
            service_message: None,
            message,
            headers: Box::new(HeaderMap::new()),
            retry_after: None,
            kind,
            decode_ns: None,
        }
    }
}

impl From<WireError> for SdkServiceError {
    fn from(error: WireError) -> Self {
        Self::from_wire_error(error)
    }
}

pub fn header_body_codes_disagree(error: &SdkServiceError) -> bool {
    let Some(body_code) = error.service_code.as_deref() else {
        return false;
    };
    ["x-amzn-errortype", "x-amz-errortype"]
        .into_iter()
        .flat_map(|name| error.headers.get_all(name).into_iter())
        .filter_map(|value| value.to_str().ok())
        .map(normalized_code)
        .any(|header_code| header_code != normalized_code(body_code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::HeaderValue;

    #[test]
    fn fast_page_preserves_decode_ns() {
        let page = FastPage::new(
            serde_json::json!({"Account": "123456789012"}),
            HeaderMap::new(),
            Some(Version::HTTP_2),
        )
        .with_decode_ns(Some(42_000));
        assert_eq!(page.decode_ns(), Some(42_000));
        assert_eq!(page.http_version, Some(Version::HTTP_2));
    }

    #[test]
    fn converts_wire_error_preserving_kind_and_retry_after() {
        let wire = WireError::throttled("Rate exceeded", Some(Duration::from_millis(1500)));
        let err = SdkServiceError::from(wire);
        assert_eq!(err.kind, SdkErrorKind::Throttled);
        assert_eq!(
            err.retry_after,
            Some(RetryAfter::Delay(Duration::from_millis(1500)))
        );
        assert_eq!(err.message, "Rate exceeded");
    }

    #[test]
    fn classifies_http_error_via_aws_wire() {
        let mut headers = HeaderMap::new();
        headers.insert("x-amz-retry-after", HeaderValue::from_static("1500"));
        let err = SdkServiceError::from_http_response(
            StatusCode::TOO_MANY_REQUESTS,
            headers,
            br#"{"__type":"ThrottlingException","message":"Rate exceeded"}"#,
            AwsProtocol::AwsJson1_1,
        );
        assert_eq!(err.kind, SdkErrorKind::Throttled);
        assert_eq!(
            err.retry_after,
            Some(RetryAfter::Delay(Duration::from_millis(1500)))
        );
        assert!(err.message.contains("Throttle (ThrottlingException)"));
    }

    #[test]
    fn detects_header_body_code_disagreement() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-amzn-errortype",
            HeaderValue::from_static("AccessDeniedException:http://internal"),
        );
        let err = SdkServiceError::new(
            Some(StatusCode::FORBIDDEN),
            Some("UnknownOperationException".into()),
            "mismatch",
            headers,
        );
        assert!(header_body_codes_disagree(&err));
    }
}

#[cfg(test)]
mod duplicate_error_header_tests {
    use super::*;
    use http::HeaderValue;

    #[test]
    fn compares_all_error_type_headers() {
        let mut headers = HeaderMap::new();
        headers.append("x-amzn-errortype", HeaderValue::from_static("First"));
        headers.append("x-amzn-errortype", HeaderValue::from_static("Second"));
        let error = SdkServiceError::new(
            Some(StatusCode::BAD_REQUEST),
            Some("First".into()),
            "test",
            headers,
        );
        assert!(header_body_codes_disagree(&error));
    }
}
