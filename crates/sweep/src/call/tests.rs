use super::*;
use crate::{consumer_fixture as fixture, execution::page::cursor::Cursor};
use inventory_core::catalog::runtime::RuntimeCatalog;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn denied_http_status_is_not_retried() {
    let error = aws_wire::response::DecodeError::Invalid("service error CBOR is not a map");
    let none = http::HeaderMap::new();
    assert!(matches!(
        status_fallback(http::StatusCode::FORBIDDEN, &none, &error),
        ApiError::Denied(message)
            if message == "HTTP 403 Forbidden: invalid response: service error CBOR is not a map"
    ));
    assert!(matches!(
        status_fallback(http::StatusCode::TOO_MANY_REQUESTS, &none, &error),
        ApiError::Throttled(message)
            if message == "HTTP 429 Too Many Requests: invalid response: service error CBOR is not a map"
    ));
}

#[test]
fn undecodable_429_and_503_keep_the_retry_after_header() {
    let error = aws_wire::response::DecodeError::Invalid("service error CBOR is not a map");
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::RETRY_AFTER,
        http::HeaderValue::from_static("7"),
    );
    let delay = inventory_engine::limiter::RetryAfter::Delay(std::time::Duration::from_secs(7));
    for (status, expected) in [
        (http::StatusCode::TOO_MANY_REQUESTS, RetryKind::Throttled),
        (http::StatusCode::SERVICE_UNAVAILABLE, RetryKind::Transient),
    ] {
        assert!(matches!(
            status_fallback(status, &headers, &error),
            ApiError::RetryAfter { kind, retry_after, .. } if kind == expected && retry_after == delay
        ));
    }
}

#[test]
fn given_code_free_service_error_when_classified_then_status_is_reported() {
    let error = aws_wire::response::errors::ServiceError {
        class: aws_wire::response::errors::ErrorClass::Fatal,
        code: None,
        retry_after: None,
    };
    assert!(matches!(
        classify_service(error, http::StatusCode::NOT_FOUND),
        ApiError::Permanent(message) if message == "HTTP 404 Not Found"
    ));
}

fn classified_error(code: Option<&str>, class: aws_wire::response::errors::ErrorClass) -> ApiError {
    classify_service(
        aws_wire::response::errors::ServiceError {
            class,
            code: code.map(str::to_owned),
            retry_after: None,
        },
        http::StatusCode::BAD_REQUEST,
    )
}

fn classified_transport(error: aws_wire::transport::TransportError) -> ApiError {
    super::transport(error)
}

fn is_retryable_error(error: &ApiError) -> bool {
    matches!(
        error,
        ApiError::Timeout
            | ApiError::Throttled(_)
            | ApiError::Transient(_)
            | ApiError::RetryAfter { .. }
    )
}

#[test]
fn given_deterministic_aws_errors_when_model_marks_retryable_then_classifier_stops() {
    use aws_wire::response::errors::ErrorClass;
    [
        "AccessDeniedException",
        "UnrecognizedClientException",
        "OptInRequired",
        "InvalidAction",
        "UnknownOperation",
        "ValidationException",
    ]
    .into_iter()
    .for_each(|code| {
        assert!(!is_retryable_error(&classified_error(
            Some(code),
            ErrorClass::Retryable
        )));
    });
}

/// Classifies with the aws-wire class forced to `Fatal`, so only the sweep table can yield a
/// retry class.
fn retry_kind(status: http::StatusCode, code: Option<&str>) -> Option<RetryKind> {
    let error = aws_wire::response::errors::ServiceError {
        class: aws_wire::response::errors::ErrorClass::Fatal,
        code: code.map(str::to_owned),
        retry_after: None,
    };
    match classify_service(error, status) {
        ApiError::Throttled(_) => Some(RetryKind::Throttled),
        ApiError::Transient(_) => Some(RetryKind::Transient),
        _ => None,
    }
}

#[test]
fn aws_sdk_retry_table_classifies_every_listed_code_and_status() {
    use http::StatusCode;
    const SPEC_THROTTLE_CODES: [&str; 14] = [
        "Throttling",
        "ThrottlingException",
        "ThrottledException",
        "RequestThrottledException",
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
    const SPEC_TRANSIENT_CODES: [&str; 8] = [
        "RequestTimeout",
        "RequestTimeoutException",
        "InternalError",
        "InternalFailure",
        "InternalServerError",
        "ServiceUnavailable",
        "ServiceUnavailableException",
        "Unavailable",
    ];
    for code in SPEC_THROTTLE_CODES {
        for spelled in [code.to_owned(), format!("com.amazon#{code}")] {
            assert_eq!(
                retry_kind(StatusCode::BAD_REQUEST, Some(&spelled)),
                Some(RetryKind::Throttled),
                "throttle code {spelled}"
            );
        }
    }
    for code in SPEC_TRANSIENT_CODES {
        for spelled in [code.to_owned(), format!("com.amazon#{code}")] {
            assert_eq!(
                retry_kind(StatusCode::BAD_REQUEST, Some(&spelled)),
                Some(RetryKind::Transient),
                "transient code {spelled}"
            );
        }
    }
    for (status, expected) in [
        (StatusCode::TOO_MANY_REQUESTS, RetryKind::Throttled),
        (StatusCode::INTERNAL_SERVER_ERROR, RetryKind::Transient),
        (StatusCode::BAD_GATEWAY, RetryKind::Transient),
        (StatusCode::SERVICE_UNAVAILABLE, RetryKind::Transient),
        (StatusCode::GATEWAY_TIMEOUT, RetryKind::Transient),
    ] {
        assert_eq!(retry_kind(status, None), Some(expected), "status {status}");
    }
    assert_eq!(
        retry_kind(StatusCode::SERVICE_UNAVAILABLE, Some("ThrottlingException")),
        Some(RetryKind::Throttled),
        "throttle code takes precedence over a transient status"
    );
    assert_eq!(
        retry_kind(StatusCode::INTERNAL_SERVER_ERROR, Some("AmbiguousService")),
        None,
        "deterministic code is not made retryable by a 5xx status"
    );
}

#[test]
fn retry_after_header_is_honoured_for_throttle_and_transient_classes() {
    use inventory_engine::limiter::RetryAfter;
    let delay = std::time::Duration::from_secs(7);
    let throttled = classify_service(
        aws_wire::response::errors::ServiceError {
            class: aws_wire::response::errors::ErrorClass::Fatal,
            code: Some("ThrottlingException".to_owned()),
            retry_after: Some(delay),
        },
        http::StatusCode::BAD_REQUEST,
    );
    assert!(matches!(
        throttled,
        ApiError::RetryAfter { kind: RetryKind::Throttled, retry_after: RetryAfter::Delay(d), .. }
            if d == delay
    ));
    let transient = classify_service(
        aws_wire::response::errors::ServiceError {
            class: aws_wire::response::errors::ErrorClass::Fatal,
            code: None,
            retry_after: Some(delay),
        },
        http::StatusCode::SERVICE_UNAVAILABLE,
    );
    assert!(matches!(
        transient,
        ApiError::RetryAfter { kind: RetryKind::Transient, retry_after: RetryAfter::Delay(d), .. }
            if d == delay
    ));
}

#[test]
fn given_modeled_retryable_400_or_expired_credentials_when_classified_then_retry_is_allowed() {
    use aws_wire::response::errors::ErrorClass;
    [
        (Some("RetryableFailure"), ErrorClass::Retryable),
        (Some("ExpiredToken"), ErrorClass::ExpiredToken),
        (Some("ExpiredSignature"), ErrorClass::ExpiredSignature),
    ]
    .into_iter()
    .for_each(|(code, class)| {
        assert!(matches!(
            classified_error(code, class),
            ApiError::Transient(_)
        ));
    });
}

#[test]
fn given_authoritative_missing_endpoint_when_mapped_then_scope_is_unobserved() {
    let missing = classified_transport(aws_wire::transport::TransportError::NameResolution);
    assert!(matches!(missing, ApiError::EndpointAbsent));
    assert!(!is_retryable_error(&missing));
    let resolver_error = classified_transport(aws_wire::transport::TransportError::Resolver(
        Box::new(std::io::Error::other("SERVFAIL")),
    ));
    assert!(matches!(resolver_error, ApiError::Transient(_)));
}

#[test]
fn given_timeout_refused_connection_or_tls_handshake_eof_then_retry_is_allowed() {
    let timeout = aws_wire::transport::TransportError::Timeout;
    assert!(matches!(classified_transport(timeout), ApiError::Timeout));
    let read_timeout = aws_wire::transport::TransportError::Io(Box::new(std::io::Error::from(
        std::io::ErrorKind::TimedOut,
    )));
    assert!(matches!(
        classified_transport(read_timeout),
        ApiError::Timeout
    ));
    let refused = aws_wire::transport::TransportError::Connect(Box::new(std::io::Error::from(
        std::io::ErrorKind::ConnectionRefused,
    )));
    assert!(matches!(
        classified_transport(refused),
        ApiError::Transient(_)
    ));
    let tls_eof = aws_wire::transport::TransportError::Tls(Box::new(std::io::Error::from(
        std::io::ErrorKind::UnexpectedEof,
    )));
    assert!(matches!(
        classified_transport(tls_eof),
        ApiError::Transient(_)
    ));
}

#[test]
fn given_invalid_endpoint_when_transport_fails_then_retry_is_not_allowed() {
    let endpoint = aws_wire::transport::TransportError::InvalidRequest("URI authority");
    assert!(matches!(
        classified_transport(endpoint),
        ApiError::Permanent(_)
    ));
}

const FIREHOSE_OMITTED: &str = r#"{"DeliveryStreamNames":["alpha"]}"#;
const FIREHOSE_FALSE: &str = r#"{"DeliveryStreamNames":["alpha"],"HasMoreDeliveryStreams":false}"#;
const FIREHOSE_TRUE: &str = r#"{"DeliveryStreamNames":["alpha"],"HasMoreDeliveryStreams":true}"#;

const IAM_ROLES_OPEN: &str = "<ListRolesResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><ListRolesResult><Roles><member><RoleName>alpha</RoleName></member></Roles>";
const IAM_ROLES_CLOSE: &str = "</ListRolesResult><ResponseMetadata><RequestId>r</RequestId></ResponseMetadata></ListRolesResponse>";

fn continues(
    compiled: &fixture::Compiled,
    service: &str,
    operation: &str,
    body: &str,
) -> TestResult<bool> {
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup(service, operation)
        .ok_or("enumeration plan missing")?;
    let response = Response {
        status: http::StatusCode::OK,
        headers: http::HeaderMap::new(),
        body: bytes::Bytes::copy_from_slice(body.as_bytes()),
        version: http::Version::HTTP_11,
    };
    let page = decode_response(plan, response, false)?;
    let next = Cursor::default().next(plan.pagination(), &page.record, &page.headers, 10)?;
    Ok(next.is_some())
}
#[test]
fn given_xray_tag_pages_when_cursor_is_null_then_collection_ends_without_accepting_null_tags()
-> TestResult {
    let compiled = fixture::compile(
        "xray",
        "2016-04-12",
        &["GetGroups", "GetSamplingRules", "ListTagsForResource"],
    )?;
    assert!(!continues(
        &compiled,
        "xray",
        "ListTagsForResource",
        r#"{"Tags":[],"NextToken":null}"#,
    )?);
    assert!(continues(
        &compiled,
        "xray",
        "ListTagsForResource",
        r#"{"Tags":[{"Key":"Owner","Value":"ops"}],"NextToken":"page-2"}"#,
    )?);
    assert!(
        continues(
            &compiled,
            "xray",
            "ListTagsForResource",
            r#"{"Tags":[{"Key":"Owner","Value":null}],"NextToken":null}"#,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn numeric_datetime_fixture_is_accepted_only_for_explicit_endpoint_override() -> TestResult {
    let compiled = fixture::compile("resource-explorer-2", "2022-07-28", &["GetIndex"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("resource-explorer-2", "GetIndex")
        .ok_or("GetIndex fixture plan missing")?;
    let response = || Response {
        status: http::StatusCode::OK,
        headers: http::HeaderMap::new(),
        body: bytes::Bytes::from_static(br#"{"CreatedAt":1795446406.337384223}"#),
        version: http::Version::HTTP_11,
    };
    assert!(decode_response(plan, response(), false).is_err());
    assert!(decode_response(plan, response(), true).is_ok());
    Ok(())
}

#[test]
fn given_json_page_omitting_required_truncation_flag_when_decoding_then_page_errors() -> TestResult
{
    let compiled = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    let error = continues(
        &compiled,
        "firehose",
        "ListDeliveryStreams",
        FIREHOSE_OMITTED,
    )
    .err()
    .ok_or("omitted completion flag must not complete the enumeration")?;
    assert!(error.to_string().contains("truncated flag"), "{error}");
    Ok(())
}

#[test]
fn given_json_page_with_explicit_false_flag_when_decoding_then_enumeration_completes() -> TestResult
{
    let compiled = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    assert!(!continues(
        &compiled,
        "firehose",
        "ListDeliveryStreams",
        FIREHOSE_FALSE
    )?);
    Ok(())
}

#[test]
fn given_json_page_with_explicit_true_flag_when_decoding_then_enumeration_continues() -> TestResult
{
    let compiled = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    assert!(continues(
        &compiled,
        "firehose",
        "ListDeliveryStreams",
        FIREHOSE_TRUE
    )?);
    Ok(())
}

#[test]
fn given_xml_page_omitting_defaulted_truncation_flag_when_decoding_then_page_errors() -> TestResult
{
    let compiled = fixture::compile("iam", "2010-05-08", &["ListRoles"])?;
    let body = format!("{IAM_ROLES_OPEN}<Marker>next</Marker>{IAM_ROLES_CLOSE}");
    let error = continues(&compiled, "iam", "ListRoles", &body)
        .err()
        .ok_or("omitted completion flag must not complete the enumeration")?;
    assert!(error.to_string().contains("truncated flag"), "{error}");
    Ok(())
}

#[test]
fn given_xml_page_with_explicit_false_flag_when_decoding_then_enumeration_completes() -> TestResult
{
    let compiled = fixture::compile("iam", "2010-05-08", &["ListRoles"])?;
    let body = format!("{IAM_ROLES_OPEN}<IsTruncated>false</IsTruncated>{IAM_ROLES_CLOSE}");
    assert!(!continues(&compiled, "iam", "ListRoles", &body)?);
    Ok(())
}

#[test]
fn given_xml_page_with_explicit_true_flag_when_decoding_then_enumeration_continues() -> TestResult {
    let compiled = fixture::compile("iam", "2010-05-08", &["ListRoles"])?;
    let body = format!(
        "{IAM_ROLES_OPEN}<IsTruncated>true</IsTruncated><Marker>next</Marker>{IAM_ROLES_CLOSE}"
    );
    assert!(continues(&compiled, "iam", "ListRoles", &body)?);
    Ok(())
}

#[test]
fn given_retryable_credentials_when_mapped_then_failure_is_transient() {
    let failure = CredentialFailure {
        retryable: true,
        message: "credential provider unavailable".to_owned(),
    };
    let outcome = credential_error(failure);
    assert!(
        matches!(outcome, ApiError::Transient(message) if message == "credential provider unavailable")
    );
}

#[test]
fn given_permanent_credentials_when_mapped_then_failure_is_permanent() {
    let failure = CredentialFailure {
        retryable: false,
        message: "credential configuration invalid".to_owned(),
    };
    let outcome = credential_error(failure);
    assert!(
        matches!(outcome, ApiError::Permanent(message) if message == "credential configuration invalid")
    );
}
#[test]
fn given_s3_list_buckets_when_selecting_payload_header_then_checksum_is_included() {
    assert_eq!(
        payload_header(
            inventory_core::catalog::runtime::EndpointPathMode::Standard,
            "s3",
            "ListBuckets",
        ),
        PayloadHeader::Include,
    );
}

#[test]
fn given_other_standard_operation_when_selecting_payload_header_then_generic_mode_is_preserved() {
    assert_eq!(
        payload_header(
            inventory_core::catalog::runtime::EndpointPathMode::Standard,
            "s3",
            "GetBucketLocation",
        ),
        PayloadHeader::Omit,
    );
}

#[test]
fn given_s3_path_mode_when_selecting_payload_header_then_checksum_is_included() {
    assert_eq!(
        payload_header(
            inventory_core::catalog::runtime::EndpointPathMode::S3,
            "s3",
            "GetObject",
        ),
        PayloadHeader::Include,
    );
}
#[test]
fn given_standard_path_s3_list_buckets_when_signed_then_empty_hash_is_outgoing_and_signed()
-> TestResult {
    let credentials = aws_wire::sign::Credentials::new("AKIDEXAMPLE", "fixture-secret", None)?;
    let scope = Scope {
        region: Region::new("us-east-1")?,
        name: SigningName::new("s3")?,
    };
    let headers = aws_wire::sign::sign(
        &credentials,
        &scope,
        SystemTime::UNIX_EPOCH,
        Request {
            method: &http::Method::GET,
            uri: "http://s3.amazonaws.com/",
            headers: &http::HeaderMap::new(),
            body: Body::Bytes(b""),
            payload_header: payload_header(
                inventory_core::catalog::runtime::EndpointPathMode::Standard,
                "s3",
                "ListBuckets",
            ),
        },
        PathMode::Standard,
    )?;
    assert_eq!(
        headers
            .get("x-amz-content-sha256")
            .and_then(|value| value.to_str().ok()),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
    let authorization = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .ok_or("authorization header absent")?;
    let signed_headers = authorization
        .split("SignedHeaders=")
        .nth(1)
        .and_then(|value| value.split(',').next())
        .ok_or("signed header list absent")?;
    assert_eq!(signed_headers, "host;x-amz-content-sha256;x-amz-date");
    Ok(())
}
#[test]
fn given_explicit_truncation_flags_when_decoded_then_record_bytes_match_plain_decode() -> TestResult
{
    let firehose = fixture::compile("firehose", "2015-08-04", &["ListDeliveryStreams"])?;
    compare_decode_bytes(
        &firehose,
        "firehose",
        "ListDeliveryStreams",
        FIREHOSE_FALSE.as_bytes(),
    )?;
    compare_decode_bytes(
        &firehose,
        "firehose",
        "ListDeliveryStreams",
        FIREHOSE_TRUE.as_bytes(),
    )?;
    let iam = fixture::compile("iam", "2010-05-08", &["ListRoles"])?;
    for value in ["false", "true"] {
        let body = format!("{IAM_ROLES_OPEN}<IsTruncated>{value}</IsTruncated>{IAM_ROLES_CLOSE}");
        compare_decode_bytes(&iam, "iam", "ListRoles", body.as_bytes())?;
    }
    Ok(())
}

fn compare_decode_bytes(
    compiled: &fixture::Compiled,
    service_name: &str,
    operation_name: &str,
    body: &[u8],
) -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup(service_name, operation_name)
        .ok_or("enumeration plan missing")?;
    let response = Response {
        status: http::StatusCode::OK,
        headers: http::HeaderMap::new(),
        body: bytes::Bytes::copy_from_slice(body),
        version: http::Version::HTTP_11,
    };
    let actual = decode_record(plan, &response, false, false)?;
    let limits =
        aws_wire::response::DecodeLimits::default().excluding_members(plan.excluded_members());
    let context = aws_wire::response::ResponseContext {
        service: plan.service(),
        operation: plan.operation(),
        protocol: protocol(plan.protocol()),
        body,
        headers: &response.headers,
        status: response.status,
        limits,
    };
    let expected = aws_wire::response::decode(context)?;
    assert_eq!(actual.as_bytes(), expected.as_bytes());
    Ok(())
}
