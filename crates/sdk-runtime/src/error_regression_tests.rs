use std::fmt;
use std::time::Duration;

use aws_smithy_runtime_api::client::dns::ResolveDnsError;
use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
use aws_smithy_runtime_api::client::result::{ConnectorError, SdkError};
use aws_smithy_runtime_api::http::StatusCode;
use aws_smithy_types::body::SdkBody;

use super::{SdkErrorKind, map_sdk_error};
use inventory_engine::limiter::{ApiError, RetryAfter, RetryKind};

#[derive(Debug)]
struct TestModeledError;

impl fmt::Display for TestModeledError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("modeled error")
    }
}

impl std::error::Error for TestModeledError {}

impl aws_smithy_types::error::metadata::ProvideErrorMetadata for TestModeledError {
    fn meta(&self) -> &aws_smithy_types::error::ErrorMetadata {
        &aws_smithy_types::error::metadata::EMPTY_ERROR_METADATA
    }
}

impl aws_smithy_types::retry::ProvideErrorKind for TestModeledError {
    fn retryable_error_kind(&self) -> Option<aws_smithy_runtime_api::client::retries::ErrorKind> {
        None
    }

    fn code(&self) -> Option<&str> {
        None
    }
}

#[derive(Debug)]
struct HyperDnsConnectError(std::io::Error);

impl fmt::Display for HyperDnsConnectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("dns error")
    }
}

impl std::error::Error for HyperDnsConnectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

pub(crate) fn map_dispatch_error(connector: ConnectorError) -> super::SdkServiceError {
    let error = SdkError::<TestModeledError, HttpResponse>::dispatch_failure(connector);
    map_sdk_error(&error)
}

fn dispatch_error(connector: ConnectorError) -> SdkErrorKind {
    map_dispatch_error(connector).kind
}

#[test]
fn raw_unmodeled_error_body_preserves_service_code_and_message()
-> Result<(), Box<dyn std::error::Error>> {
    let response = HttpResponse::new(
        StatusCode::try_from(400_u16)?,
        SdkBody::from(r#"{"__type":"UnsupportedOperation","message":"not served"}"#),
    );
    let error =
        SdkError::<TestModeledError, HttpResponse>::service_error(TestModeledError, response);
    let mapped = map_sdk_error(&error);
    crate::check_eq(mapped.service_code.as_deref(), Some("UnsupportedOperation"))?;
    crate::check_eq(mapped.service_message(), "not served")?;
    crate::check_eq(
        mapped.message.as_str(),
        "AWS service failure: NotSupported (UnsupportedOperation): not served",
    )?;
    crate::check_eq(mapped.kind, SdkErrorKind::UnsupportedType)?;
    Ok(())
}

#[test]
fn malformed_forbidden_error_body_keeps_access_denied_classification()
-> Result<(), Box<dyn std::error::Error>> {
    let response = HttpResponse::new(
        StatusCode::try_from(403_u16)?,
        SdkBody::from("not a JSON error"),
    );
    let error = SdkError::<TestModeledError, HttpResponse>::response_error(
        std::io::Error::other("decode failed"),
        response,
    );
    let mapped = map_sdk_error(&error);
    crate::check_eq(mapped.kind, SdkErrorKind::Denied)?;
    crate::check_eq(
        mapped.message.as_str(),
        "HTTP 403 Forbidden: invalid response: service error JSON is not an object",
    )?;
    crate::check_eq(
        mapped.into_api_error(),
        ApiError::Denied(
            "HTTP 403 Forbidden: invalid response: service error JSON is not an object".to_owned(),
        ),
    )?;
    Ok(())
}

#[test]
fn unmodeled_aws_route_rejections_are_unsupported_but_generic_not_found_is_not()
-> Result<(), Box<dyn std::error::Error>> {
    for (status, body, kind, code) in [
        (
            404,
            "<UnknownOperationException/>\n",
            SdkErrorKind::UnsupportedType,
            Some("UnknownOperationException"),
        ),
        (
            404,
            "No method found matching route.",
            SdkErrorKind::UnsupportedType,
            Some("UnknownOperation"),
        ),
        (
            400,
            "Unknown Operation",
            SdkErrorKind::UnsupportedType,
            Some("UnknownOperation"),
        ),
        (
            404,
            r#"{"message":"Unknown Operation"}"#,
            SdkErrorKind::UnsupportedType,
            Some("UnknownOperation"),
        ),
        (
            404,
            r#"{"message":"No method found matching route."}"#,
            SdkErrorKind::UnsupportedType,
            Some("UnknownOperation"),
        ),
        (
            404,
            r#"{"code":"ResourceNotFoundException","message":"Unknown Operation"}"#,
            SdkErrorKind::Permanent,
            Some("ResourceNotFoundException"),
        ),
        (404, "Not Found", SdkErrorKind::Permanent, None),
        (
            403,
            "<UnknownOperationException/>",
            SdkErrorKind::Denied,
            None,
        ),
        (503, "Unknown Operation", SdkErrorKind::Transient, None),
    ] {
        let response = HttpResponse::new(StatusCode::try_from(status)?, SdkBody::from(body));
        let error = SdkError::<TestModeledError, HttpResponse>::response_error(
            std::io::Error::other("decode failed"),
            response,
        );
        let mapped = map_sdk_error(&error);
        crate::check_eq(mapped.kind, kind)
            .map_err(|error| std::io::Error::other(format!("{status} {body} {error}")))?;
        crate::check_eq(mapped.service_code.as_deref(), code)
            .map_err(|error| std::io::Error::other(format!("{status} {body} {error}")))?;
    }
    Ok(())
}

#[test]
fn malformed_retry_after_is_ignored_and_large_delay_is_clamped()
-> Result<(), Box<dyn std::error::Error>> {
    let invalid = mapped_throttle("later")?;
    crate::check_eq(invalid.kind, SdkErrorKind::Throttled)?;
    crate::check_eq(invalid.retry_after, None)?;
    crate::check_eq(
        matches!(invalid.into_api_error(), ApiError::Throttled(_)),
        true,
    )?;

    let large = mapped_throttle("301")?;
    crate::check_eq(
        large.retry_after,
        Some(RetryAfter::Delay(Duration::from_secs(300))),
    )?;
    match large.into_api_error() {
        ApiError::RetryAfter {
            kind,
            retry_after: RetryAfter::Delay(duration),
            ..
        } => {
            crate::check_eq(kind, RetryKind::Throttled)?;
            crate::check_eq(duration, Duration::from_secs(300))?;
        }
        other => return Err(format!("expected throttled retry, got {other:?}").into()),
    }
    Ok(())
}

fn mapped_throttle(
    hint: &'static str,
) -> Result<super::SdkServiceError, Box<dyn std::error::Error>> {
    let mut response = HttpResponse::new(StatusCode::try_from(429_u16)?, SdkBody::empty());
    response.headers_mut().try_insert("retry-after", hint)?;
    let error =
        SdkError::<TestModeledError, HttpResponse>::service_error(TestModeledError, response);
    Ok(map_sdk_error(&error))
}

#[test]
fn connector_not_found_without_host_evidence_is_retryable() {
    let local_file = ConnectorError::other(
        Box::new(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "local trust store was not found",
        )),
        None,
    );
    assert_eq!(dispatch_error(local_file), SdkErrorKind::Transient);
}

#[test]
fn explicit_nxdomain_with_untyped_io_error_marks_the_host_absent() {
    let missing_host = ConnectorError::other(
        Box::new(ResolveDnsError::new(std::io::Error::other("NXDOMAIN"))),
        None,
    );
    assert_eq!(dispatch_error(missing_host), SdkErrorKind::EndpointAbsent);
}

#[test]
fn dispatch_failures_only_mark_confirmed_missing_hosts_as_absent() {
    let absent = ConnectorError::other(
        Box::new(HyperDnsConnectError(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no address associated with hostname",
        ))),
        None,
    );
    let transient_dns = ConnectorError::other(
        Box::new(ResolveDnsError::new(std::io::Error::other(
            "temporary DNS failure",
        ))),
        None,
    );
    let temporary_name_lookup = ConnectorError::other(
        Box::new(HyperDnsConnectError(std::io::Error::other(
            "temporary failure in name resolution",
        ))),
        None,
    );
    let network_unreachable = ConnectorError::other(
        Box::new(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "Network unreachable",
        )),
        None,
    );
    assert_eq!(dispatch_error(absent), SdkErrorKind::EndpointAbsent);
    assert_eq!(dispatch_error(transient_dns), SdkErrorKind::Transient);
    assert_eq!(
        dispatch_error(temporary_name_lookup),
        SdkErrorKind::Transient
    );
    assert_eq!(dispatch_error(network_unreachable), SdkErrorKind::Transient);
}

#[test]
fn response_body_limit_failure_is_permanent() {
    let connector =
        ConnectorError::other(Box::new(crate::BodyLimitError::TooLarge { limit: 3 }), None);
    assert_eq!(dispatch_error(connector), SdkErrorKind::Permanent);
}

proptest::proptest! {
    // Misclassifying a resource 404 as an undeployed API drops an entire scope.
    // Only the exact one-field message envelope may identify a missing route.
    #[test]
    fn resource_context_prevents_route_inference(
        id in "[A-Za-z0-9_-]{1,64}",
        marker in proptest::sample::select(vec![
            "Unknown Operation",
            "No method found matching route.",
            "<UnknownOperationException/>",
        ]),
    ) {
        let body = serde_json::json!({"message": marker, "resourceId": id});
        let response = HttpResponse::new(StatusCode::try_from(404_u16)?, SdkBody::from(body.to_string()));
        let error = SdkError::<TestModeledError, HttpResponse>::response_error(
            std::io::Error::other("decode failed"), response,
        );
        let mapped = map_sdk_error(&error);
        proptest::prop_assert_eq!(mapped.kind, SdkErrorKind::Permanent);
        proptest::prop_assert_eq!(mapped.service_code, None);
    }

    #[test]
    fn near_miss_route_signatures_preserve_resource_failure(
        suffix in "[A-Za-z0-9!./-]{1,32}",
        prefix in proptest::bool::ANY,
    ) {
        let body = if prefix { format!("{suffix}Unknown Operation") } else { format!("Unknown Operation{suffix}") };
        let response = HttpResponse::new(StatusCode::try_from(404_u16)?, SdkBody::from(body));
        let error = SdkError::<TestModeledError, HttpResponse>::response_error(
            std::io::Error::other("decode failed"), response,
        );
        let mapped = map_sdk_error(&error);
        proptest::prop_assert_eq!(mapped.kind, SdkErrorKind::Permanent);
        proptest::prop_assert_eq!(mapped.service_code, None);
    }
}
