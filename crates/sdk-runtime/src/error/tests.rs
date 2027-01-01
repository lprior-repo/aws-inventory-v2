#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate mapping errors with `?`"
)]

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
fn retry_after_http_date_is_measured_against_the_supplied_now()
-> Result<(), Box<dyn std::error::Error>> {
    use std::time::SystemTime;

    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let future = httpdate::fmt_http_date(now + Duration::from_secs(30));
    let past = httpdate::fmt_http_date(now - Duration::from_secs(30));

    let mut headers = http::HeaderMap::new();
    headers.insert(
        RETRY_AFTER,
        HeaderValue::from_str(&future).map_err(|error| error.to_string())?,
    );
    assert_eq!(
        super::retry_after_from_headers(&headers, now),
        Some(RetryAfter::Delay(Duration::from_secs(30)))
    );

    headers.clear();
    headers.insert(
        RETRY_AFTER,
        HeaderValue::from_str(&past).map_err(|error| error.to_string())?,
    );
    assert_eq!(
        super::retry_after_from_headers(&headers, now),
        Some(RetryAfter::Delay(Duration::ZERO))
    );
    Ok(())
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
    assert_eq!(
        super::classify(Some(StatusCode::FORBIDDEN), Some("RequestExpired")),
        SdkErrorKind::Transient
    );
    for code in ["ExpiredToken", "ExpiredSignature", "RequestExpired"] {
        assert_eq!(
            super::classify(Some(StatusCode::BAD_REQUEST), Some(code)),
            SdkErrorKind::Transient,
            "{code}"
        );
    }
}

#[test]
fn retry_after_is_retained_when_mapping_raw_sdk_responses() -> Result<(), Box<dyn std::error::Error>>
{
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
        let error =
            SdkError::<TestModeledError, HttpResponse>::service_error(TestModeledError, response);
        let mapped = super::map_sdk_error(&error);
        crate::check_eq(mapped.kind, kind)?;
        crate::check_eq(
            mapped.retry_after,
            Some(RetryAfter::Delay(Duration::from_secs(2))),
        )?;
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
    crate::check_eq(mapped.kind, SdkErrorKind::Permanent)?;
    crate::check_eq(mapped.message.starts_with("response decode failure:"), true)?;
    crate::check_eq(mapped.message.contains("invalid response"), true)?;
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
        super::narrow_f32(1.0 + f64::from(f32::EPSILON) / 2.0),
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
    let inner_throttled =
        SdkError::<TestModeledError, HttpResponse>::construction_failure(throttled);
    let inner_refresh = SdkError::<TestModeledError, HttpResponse>::construction_failure(refresh);
    let inner_throttled_2 = super::map_sdk_error(&inner_throttled);
    let inner_refresh_2 = super::map_sdk_error(&inner_refresh);
    assert_eq!(inner_throttled_2.kind, SdkErrorKind::Throttled);
    assert!(matches!(
        inner_throttled_2.into_api_error(),
        ApiError::Throttled(_)
    ));
    assert_eq!(inner_refresh_2.kind, SdkErrorKind::Transient);
    assert!(matches!(
        inner_refresh_2.into_api_error(),
        ApiError::Transient(_)
    ));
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

#[test]
fn narrow_f32_rounds_printed_extremes_before_overflow_check() {
    assert_eq!(super::narrow_f32(3.402_823_5e38), Some(f32::MAX));
    assert_eq!(super::narrow_f32(-3.402_823_5e38), Some(f32::MIN));
    assert_eq!(super::narrow_f32(f64::from(f32::MAX) * 2.0), None);

    assert_eq!(super::narrow_f32(3.402_823_567_797_336_6e38), None);
    assert_eq!(super::narrow_f32(-3.402_823_567_797_336_6e38), None);
}

#[test]
fn credential_failures_wrapped_as_dispatch_failures_keep_their_kind() {
    use aws_credential_types::provider::error::CredentialsError;

    let absent =
        SdkServiceError::dispatch_failure(Box::new(CredentialsError::not_loaded_no_source()));
    assert_eq!(absent.kind, SdkErrorKind::Permanent);
    let throttled = SdkServiceError::dispatch_failure(Box::new(CredentialsError::provider_error(
        std::io::Error::other(super::CREDENTIAL_PROVIDER_THROTTLED),
    )));
    assert_eq!(throttled.kind, SdkErrorKind::Throttled);
    let timed_out = SdkServiceError::dispatch_failure(Box::new(
        CredentialsError::provider_timed_out(Duration::from_secs(5)),
    ));
    assert_eq!(timed_out.kind, SdkErrorKind::Timeout);
    let refresh = SdkServiceError::dispatch_failure(Box::new(CredentialsError::provider_error(
        std::io::Error::other("refresh failed"),
    )));
    assert_eq!(refresh.kind, SdkErrorKind::Transient);
}
