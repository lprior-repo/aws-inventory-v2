use crate::SweepError;
use inventory_engine::limiter::{ApiError, RetryKind};

pub(crate) fn detail(error: &SweepError) -> String {
    let (reason, code) = classification(error);
    match code {
        Some(present_code) => format!("scope-failure:v1:{reason}:{present_code}"),
        None => format!("scope-failure:v1:{reason}"),
    }
}

pub(crate) fn is_confirmed_disabled(error: &SweepError) -> bool {
    matches!(classification(error), ("disabled", Some(_)))
}

const PROVIDER_CODES: &[(&str, &str)] = &[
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
];

fn classification(error: &SweepError) -> (&'static str, Option<&'static str>) {
    match error {
        SweepError::Api(ApiError::EndpointAbsent) => ("dns", None),
        SweepError::Api(ApiError::Timeout) => ("timeout", None),
        SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Timeout,
            ..
        })
        | SweepError::Api(ApiError::RetryExhausted {
            kind: RetryKind::Timeout,
            ..
        }) => ("timeout", None),
        SweepError::Api(ApiError::Throttled(_))
        | SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Throttled,
            ..
        })
        | SweepError::Api(ApiError::RetryExhausted {
            kind: RetryKind::Throttled,
            ..
        }) => ("throttled", None),
        SweepError::Api(ApiError::Transient(message))
        | SweepError::Api(ApiError::RetryAfter { message, .. })
        | SweepError::Api(ApiError::RetryExhausted { message, .. }) => {
            let reason = match message.strip_prefix("transient: ") {
                Some(reason) => reason,
                None => message,
            };
            if reason.starts_with("AWS service failure: Retryable (InternalFailure)") {
                ("service_error", None)
            } else {
                ("transport", None)
            }
        }
        SweepError::Api(ApiError::Denied(message)) => match provider_code(message, "denied") {
            ("input_shape", _) => ("denied", None),
            classified => classified,
        },
        SweepError::Api(ApiError::Permanent(message)) => match message.as_str() {
            value if value.starts_with("response decode failure:") => ("decode", None),
            value if value == "HTTP 404 Not Found" || value.starts_with("HTTP 404 Not Found: ") => {
                ("not_found", None)
            }
            value => provider_code(value, "unknown"),
        },
        SweepError::Api(ApiError::Prerequisite(_)) => ("prerequisite", None),
        SweepError::Absent(_) => ("absent", None),
        SweepError::Api(
            ApiError::UnsupportedType(_)
            | ApiError::Cancelled
            | ApiError::BucketSaturated
            | ApiError::Exhausted(_)
            | ApiError::InvalidConfig(_)
            | ApiError::RetryAfterRejected(_),
        )
        | SweepError::InvalidConfig(_)
        | SweepError::InvalidIdleTimeout { .. }
        | SweepError::InvalidPoolIdlePerHost { .. }
        | SweepError::Inventory(_)
        | SweepError::Record(_)
        | SweepError::Build(_)
        | SweepError::Allocation(_)
        | SweepError::Catalog(_)
        | SweepError::Model(_)
        | SweepError::Store(_)
        | SweepError::Operation(_)
        | SweepError::WorkerStart(_)
        | SweepError::WorkerPanicked
        | SweepError::ShutdownIncomplete { .. } => ("unknown", None),
    }
}

fn provider_code(message: &str, fallback: &'static str) -> (&'static str, Option<&'static str>) {
    let Some((code, _)) = message
        .strip_prefix("AWS service failure: ")
        .and_then(|metadata| metadata.split_once('('))
        .and_then(|(_, rest)| rest.split_once(')'))
    else {
        return (fallback, None);
    };
    PROVIDER_CODES
        .iter()
        .find(|(_, allowed)| code == *allowed)
        .map_or((fallback, None), |&(reason, present_code)| {
            (reason, Some(present_code))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_disabled_provider_code_is_allowlisted_and_redacted() {
        let error = SweepError::Api(ApiError::Permanent(
            "AWS service failure: Fatal (OptInRequired): secret value".to_owned(),
        ));
        assert_eq!(detail(&error), "scope-failure:v1:disabled:OptInRequired");
        assert!(is_confirmed_disabled(&error));
        assert!(!detail(&error).contains("secret value"));
    }

    #[test]
    fn denied_prerequisites_and_provider_input_shape_are_typed_without_messages() {
        let denied = SweepError::Api(ApiError::Denied(
            "AWS service failure: AccessDenied (AccessDenied): private resource".to_owned(),
        ));
        let prerequisite = SweepError::Api(ApiError::Prerequisite(
            "Please complete AWS Audit Manager setup from home page to enable this action in this account."
                .to_owned(),
        ));
        let shape = SweepError::Api(ApiError::Permanent(
            "AWS service failure: Fatal (ValidationException): private parameter".to_owned(),
        ));
        let disabled = SweepError::Api(ApiError::Denied(
            "AWS service failure: Fatal (OptInRequired): private account".to_owned(),
        ));
        let denied_shape = SweepError::Api(ApiError::Denied(
            "AWS service failure: Fatal (ValidationException): private parameter".to_owned(),
        ));
        let embedded_code = SweepError::Api(ApiError::Denied(
            "provider message: AWS service failure: Fatal (OptInRequired)".to_owned(),
        ));
        assert_eq!(detail(&denied), "scope-failure:v1:denied:AccessDenied");
        assert_eq!(detail(&disabled), "scope-failure:v1:disabled:OptInRequired");
        assert!(is_confirmed_disabled(&disabled));
        assert_eq!(detail(&denied_shape), "scope-failure:v1:denied");
        assert_eq!(detail(&embedded_code), "scope-failure:v1:denied");
        assert_eq!(detail(&prerequisite), "scope-failure:v1:prerequisite");
        assert_eq!(
            detail(&shape),
            "scope-failure:v1:input_shape:ValidationException"
        );
        assert!(!detail(&denied).contains("private resource"));
        assert!(!detail(&disabled).contains("private account"));
        assert!(!detail(&denied_shape).contains("private parameter"));
        assert!(!detail(&prerequisite).contains("Audit Manager"));
        assert!(!detail(&shape).contains("private parameter"));
    }

    #[test]
    fn service_responses_are_not_labeled_as_network_errors_or_saved_verbatim() {
        for (error, expected) in [
            (
                ApiError::RetryExhausted {
                    kind: RetryKind::Transient,
                    message: "transient: AWS service failure: Retryable (InternalFailure): private"
                        .into(),
                },
                "service_error",
            ),
            (
                ApiError::Transient(
                    "network: AWS service failure: Retryable (InternalFailure)".into(),
                ),
                "transport",
            ),
            (
                ApiError::Permanent("HTTP 404 Not Found: private".into()),
                "not_found",
            ),
            (
                ApiError::Permanent("HTTP 404 Not FoundElsewhere: private".into()),
                "unknown",
            ),
        ] {
            assert_eq!(
                detail(&SweepError::Api(error)),
                format!("scope-failure:v1:{expected}")
            );
        }
    }

    #[test]
    fn timeouts_transport_decode_and_unknown_failures_are_distinguished() {
        let timeout = SweepError::Api(ApiError::Timeout);
        let transport = SweepError::Api(ApiError::Transient("secret endpoint".to_owned()));
        let decode = SweepError::Api(ApiError::Permanent(
            "response decode failure: secret payload".to_owned(),
        ));
        let throttled = SweepError::Api(ApiError::Throttled("secret throttle detail".to_owned()));
        let unknown = SweepError::Api(ApiError::Permanent(
            "AWS service failure: Fatal (UnknownPrivateCode): secret payload".to_owned(),
        ));
        let endpoint_absent = SweepError::Api(ApiError::EndpointAbsent);
        let retry_after = SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Transient,
            message: "secret retry reason".to_owned(),
            retry_after: inventory_engine::limiter::RetryAfter::Delay(
                std::time::Duration::from_secs(1),
            ),
        });
        let retry_exhausted = SweepError::Api(ApiError::RetryExhausted {
            kind: RetryKind::Timeout,
            message: "secret budget message".to_owned(),
        });
        let retry_after_timeout = SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Timeout,
            message: "secret timeout retry".to_owned(),
            retry_after: inventory_engine::limiter::RetryAfter::Delay(
                std::time::Duration::from_secs(1),
            ),
        });
        let retry_after_throttled = SweepError::Api(ApiError::RetryAfter {
            kind: RetryKind::Throttled,
            message: "secret throttle retry".to_owned(),
            retry_after: inventory_engine::limiter::RetryAfter::Delay(
                std::time::Duration::from_secs(1),
            ),
        });
        let retry_exhausted_throttled = SweepError::Api(ApiError::RetryExhausted {
            kind: RetryKind::Throttled,
            message: "secret throttle budget".to_owned(),
        });
        let absent = SweepError::Absent("AWSOrganizationsNotInUseException".to_owned());
        assert_eq!(detail(&timeout), "scope-failure:v1:timeout");
        assert_eq!(detail(&transport), "scope-failure:v1:transport");
        assert_eq!(detail(&decode), "scope-failure:v1:decode");
        assert_eq!(detail(&throttled), "scope-failure:v1:throttled");
        assert_eq!(detail(&unknown), "scope-failure:v1:unknown");
        assert_eq!(detail(&endpoint_absent), "scope-failure:v1:dns");
        assert_eq!(detail(&retry_after), "scope-failure:v1:transport");
        assert_eq!(detail(&retry_exhausted), "scope-failure:v1:timeout");
        assert_eq!(detail(&retry_after_timeout), "scope-failure:v1:timeout");
        assert_eq!(detail(&retry_after_throttled), "scope-failure:v1:throttled");
        assert_eq!(
            detail(&retry_exhausted_throttled),
            "scope-failure:v1:throttled"
        );
        assert_eq!(detail(&absent), "scope-failure:v1:absent");
        assert!(!detail(&transport).contains("secret endpoint"));
        assert!(!detail(&decode).contains("secret payload"));
        assert!(!detail(&unknown).contains("UnknownPrivateCode"));
        assert!(!detail(&retry_after).contains("secret retry reason"));
        assert!(!detail(&retry_exhausted).contains("secret budget message"));
        assert!(!detail(&absent).contains("AWSOrganizationsNotInUseException"));
    }

    #[test]
    fn only_allowlisted_disabled_provider_codes_can_authorize_disabled_class() {
        let disabled = SweepError::Api(ApiError::Permanent(
            "AWS service failure: Fatal (AWSServiceNotEnabledException): secret".to_owned(),
        ));
        let forged = SweepError::Api(ApiError::Permanent(
            "AWS service failure: Fatal (SecretCode): secret".to_owned(),
        ));
        assert!(is_confirmed_disabled(&disabled));
        assert_eq!(
            detail(&disabled),
            "scope-failure:v1:disabled:AWSServiceNotEnabledException"
        );
        assert!(!is_confirmed_disabled(&forged));
        assert_eq!(detail(&forged), "scope-failure:v1:unknown");
    }
}

#[cfg(test)]
mod invariant_tests;
