use super::detail;
use super::is_confirmed_disabled;
use crate::SweepError;
use inventory_engine::limiter::ApiError;
use inventory_engine::limiter::RetryAfter;
use inventory_engine::limiter::RetryKind;
use std::time::Duration;

fn permanent(message: &str) -> SweepError {
    SweepError::Api(ApiError::Permanent(message.to_owned()))
}

fn denied(message: &str) -> SweepError {
    SweepError::Api(ApiError::Denied(message.to_owned()))
}

fn retry_after(kind: RetryKind, message: &str) -> SweepError {
    SweepError::Api(ApiError::RetryAfter {
        kind,
        message: message.to_owned(),
        retry_after: RetryAfter::Delay(Duration::from_secs(1)),
    })
}

fn retry_exhausted(kind: RetryKind, message: &str) -> SweepError {
    SweepError::Api(ApiError::RetryExhausted {
        kind,
        message: message.to_owned(),
    })
}

#[test]
fn retry_kind_overrides_internal_failure_metadata() {
    let message = "transient: AWS service failure: Retryable (InternalFailure): secret";
    for error in [
        retry_after(RetryKind::Timeout, message),
        retry_exhausted(RetryKind::Timeout, message),
    ] {
        assert_eq!(detail(&error), "scope-failure:v1:timeout");
    }
    for error in [
        retry_after(RetryKind::Throttled, message),
        retry_exhausted(RetryKind::Throttled, message),
    ] {
        assert_eq!(detail(&error), "scope-failure:v1:throttled");
    }
    for error in [
        retry_after(RetryKind::Transient, message),
        retry_exhausted(RetryKind::Transient, message),
        SweepError::Api(ApiError::Transient(message.to_owned())),
    ] {
        assert_eq!(detail(&error), "scope-failure:v1:service_error");
    }
    assert_eq!(
        detail(&retry_after(
            RetryKind::Transient,
            &format!("transient: {message}")
        )),
        "scope-failure:v1:transport"
    );
}

#[test]
fn provider_code_allowlist_oracle() {
    for (reason, code) in [
        ("disabled", "OptInRequired"),
        ("disabled", "OptInRequiredException"),
        ("disabled", "AWSServiceNotEnabledException"),
        ("disabled", "ServiceNotEnabledException"),
        ("disabled", "SubscriptionRequiredException"),
        ("denied", "AccessDenied"),
        ("denied", "AccessDeniedException"),
        ("denied", "Unauthorized"),
        ("denied", "UnauthorizedException"),
        ("denied", "UnauthorizedOperation"),
        ("denied", "UnrecognizedClient"),
        ("denied", "UnrecognizedClientException"),
        ("denied", "InvalidClientTokenId"),
        ("input_shape", "ValidationException"),
        ("input_shape", "InvalidParameter"),
        ("input_shape", "InvalidParameterException"),
        ("input_shape", "InvalidParameterValue"),
        ("input_shape", "MalformedQueryString"),
    ] {
        let error = permanent(&format!(
            "AWS service failure: Fatal ({code}): secret payload"
        ));
        assert_eq!(detail(&error), format!("scope-failure:v1:{reason}:{code}"));
        assert_eq!(is_confirmed_disabled(&error), reason == "disabled");
        let rejected = denied(&format!(
            "AWS service failure: Fatal ({code}): secret payload"
        ));
        let expected = if reason == "input_shape" {
            "scope-failure:v1:denied".to_owned()
        } else {
            format!("scope-failure:v1:{reason}:{code}")
        };
        assert_eq!(detail(&rejected), expected);
        assert_eq!(is_confirmed_disabled(&rejected), reason == "disabled");
    }
    let forged = permanent("AWS service failure: Fatal (SecretCode): secret payload");
    assert_eq!(detail(&forged), "scope-failure:v1:unknown");
    assert!(!is_confirmed_disabled(&forged));
}

#[test]
fn provider_code_parsing_boundaries() {
    let cases: [(&str, &str); 9] = [
        (
            "AWS service failure: Fatal (OptInRequired)",
            "scope-failure:v1:disabled:OptInRequired",
        ),
        (
            "AWS service failure: Fatal (OptInRequired) trailing",
            "scope-failure:v1:disabled:OptInRequired",
        ),
        (
            "AWS service failure: Fatal ((OptInRequired))",
            "scope-failure:v1:unknown",
        ),
        (
            "AWS service failure: Fatal (optinrequired)",
            "scope-failure:v1:unknown",
        ),
        ("AWS service failure: Fatal ()", "scope-failure:v1:unknown"),
        ("AWS service failure: Fatal", "scope-failure:v1:unknown"),
        (
            "AWS service failure: Fatal (OptInRequired",
            "scope-failure:v1:unknown",
        ),
        (
            "AWS service failure: Fatal (AccessDenied): x",
            "scope-failure:v1:denied:AccessDenied",
        ),
        (
            "AWS service failure: Fatal (ValidationException): x",
            "scope-failure:v1:input_shape:ValidationException",
        ),
    ];
    for (message, expected) in cases {
        assert_eq!(detail(&permanent(message)), expected);
    }
}

#[test]
fn is_confirmed_disabled_requires_disabled_reason_and_code() {
    let disabled = permanent("AWS service failure: Fatal (OptInRequired): secret");
    let denied_code = permanent("AWS service failure: Fatal (AccessDenied): secret");
    let shape_code = permanent("AWS service failure: Fatal (ValidationException): secret");
    let unknown_code = permanent("AWS service failure: Fatal (SecretCode): secret");
    assert!(is_confirmed_disabled(&disabled));
    assert!(!is_confirmed_disabled(&denied_code));
    assert!(!is_confirmed_disabled(&shape_code));
    assert!(!is_confirmed_disabled(&unknown_code));
    assert!(!is_confirmed_disabled(&SweepError::Api(ApiError::Timeout)));
    assert!(!is_confirmed_disabled(&SweepError::Absent(
        "secret".to_owned()
    )));
    assert_eq!(detail(&denied_code), "scope-failure:v1:denied:AccessDenied");
    assert_eq!(
        detail(&shape_code),
        "scope-failure:v1:input_shape:ValidationException"
    );
}

#[test]
fn classification_precedence_and_boundaries() {
    let cases: [(&str, &str); 6] = [
        ("HTTP 404 Not Found", "scope-failure:v1:not_found"),
        ("HTTP 404 Not Found: secret", "scope-failure:v1:not_found"),
        ("HTTP 404 Not Found ", "scope-failure:v1:unknown"),
        ("HTTP 404 Not Foundx", "scope-failure:v1:unknown"),
        ("response decode failure:", "scope-failure:v1:decode"),
        ("response decode failure", "scope-failure:v1:unknown"),
    ];
    for (message, expected) in cases {
        assert_eq!(detail(&permanent(message)), expected);
    }
    assert_eq!(
        detail(&retry_after(RetryKind::Timeout, "secret")),
        "scope-failure:v1:timeout"
    );
    assert_eq!(
        detail(&retry_after(RetryKind::Throttled, "secret")),
        "scope-failure:v1:throttled"
    );
    assert_eq!(
        detail(&retry_after(RetryKind::Transient, "secret")),
        "scope-failure:v1:transport"
    );
    assert_eq!(
        detail(&retry_exhausted(RetryKind::Timeout, "secret")),
        "scope-failure:v1:timeout"
    );
    assert_eq!(
        detail(&retry_exhausted(RetryKind::Throttled, "secret")),
        "scope-failure:v1:throttled"
    );
    assert_eq!(
        detail(&retry_exhausted(RetryKind::Transient, "secret")),
        "scope-failure:v1:transport"
    );
}

#[test]
fn detail_format_shape_and_redaction() {
    let payload = "AWS service failure: Fatal (OptInRequired): secret payload";
    for (error, reason) in [
        (SweepError::Api(ApiError::Timeout), "timeout"),
        (SweepError::Api(ApiError::EndpointAbsent), "dns"),
        (
            SweepError::Api(ApiError::Throttled(payload.to_owned())),
            "throttled",
        ),
        (
            SweepError::Api(ApiError::Prerequisite(payload.to_owned())),
            "prerequisite",
        ),
        (SweepError::Absent(payload.to_owned()), "absent"),
        (SweepError::Operation(payload), "unknown"),
        (SweepError::InvalidConfig(payload), "unknown"),
    ] {
        assert_eq!(detail(&error), format!("scope-failure:v1:{reason}"));
        assert!(!is_confirmed_disabled(&error));
    }
}

#[test]
fn denied_input_shape_falls_back_to_denied_but_permanent_does_not() {
    let denied_shape = denied("AWS service failure: Fatal (ValidationException): secret");
    let permanent_shape = permanent("AWS service failure: Fatal (ValidationException): secret");
    let denied_plain = denied("plain secret");
    let denied_unknown = denied("AWS service failure: Fatal (SecretCode): secret");
    assert_eq!(detail(&denied_shape), "scope-failure:v1:denied");
    assert_eq!(
        detail(&permanent_shape),
        "scope-failure:v1:input_shape:ValidationException"
    );
    assert_eq!(detail(&denied_plain), "scope-failure:v1:denied");
    assert_eq!(detail(&denied_unknown), "scope-failure:v1:denied");
}
