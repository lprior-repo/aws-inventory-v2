use aws_credential_types::provider::error::CredentialsError;
use std::{error::Error, fmt};

#[non_exhaustive]
pub enum CredentialError {
    InvalidProfile,
    InvalidRegion,
    InvalidCacheOptions,
    InvalidRoleOptions,
    UnresolvedRegion,
    MissingProvider,
    MissingTimeSource,
    Provider(CredentialsError),
    InvalidCredentials,
    Timeout,
    Busy,
    Expired,
    CacheUnavailable,
}

impl CredentialError {
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        if self.sts_refused() {
            return false;
        }
        match self {
            Self::Provider(
                CredentialsError::InvalidConfiguration(_)
                | CredentialsError::CredentialsNotLoaded(_),
            ) => false,
            Self::Provider(_) | Self::Timeout | Self::Busy | Self::Expired => true,
            Self::InvalidProfile
            | Self::InvalidRegion
            | Self::InvalidCacheOptions
            | Self::InvalidRoleOptions
            | Self::UnresolvedRegion
            | Self::MissingProvider
            | Self::MissingTimeSource
            | Self::CacheUnavailable
            | Self::InvalidCredentials => false,
        }
    }

    #[must_use]
    pub fn into_provider(self) -> CredentialsError {
        if self.sts_throttled() {
            return CredentialsError::provider_error(std::io::Error::other(
                CREDENTIAL_PROVIDER_THROTTLED,
            ));
        }
        if self.is_retryable() {
            CredentialsError::provider_error(self.to_string())
        } else {
            CredentialsError::invalid_configuration(self.to_string())
        }
    }

    fn sts_throttled(&self) -> bool {
        self.any_cause(|cause| {
            sts_operation_code(cause, STS_THROTTLE_CODES)
                || sts_modeled_code(cause, STS_THROTTLE_CODES)
                || cause.to_string() == CREDENTIAL_PROVIDER_THROTTLED
        })
    }

    fn sts_refused(&self) -> bool {
        self.any_cause(|cause| {
            sts_operation_code(cause, STS_REFUSAL_CODES)
                || sts_modeled_code(cause, STS_MODELED_REFUSALS)
        })
    }

    fn any_cause(&self, matches: impl Fn(&(dyn Error + 'static)) -> bool) -> bool {
        let Self::Provider(inner) = self else {
            return false;
        };
        let mut current: Option<&(dyn Error + 'static)> = Some(inner);
        while let Some(cause) = current {
            if matches(cause) {
                return true;
            }
            current = cause.source();
        }
        false
    }

    fn name(&self) -> &'static str {
        match self {
            Self::InvalidProfile => "InvalidProfile",
            Self::InvalidRegion => "InvalidRegion",
            Self::InvalidCacheOptions => "InvalidCacheOptions",
            Self::InvalidRoleOptions => "InvalidRoleOptions",
            Self::UnresolvedRegion => "UnresolvedRegion",
            Self::MissingProvider => "MissingProvider",
            Self::MissingTimeSource => "MissingTimeSource",
            Self::Provider(_) => "Provider",
            Self::InvalidCredentials => "InvalidCredentials",
            Self::Timeout => "Timeout",
            Self::Busy => "Busy",
            Self::Expired => "Expired",
            Self::CacheUnavailable => "CacheUnavailable",
        }
    }
}

impl fmt::Debug for CredentialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("CredentialError")
            .field(&self.name())
            .finish()
    }
}

impl fmt::Display for CredentialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidProfile => "AWS profile name is invalid or too long",
            Self::InvalidRegion => "AWS region is invalid or too long",
            Self::InvalidCacheOptions => "AWS credential cache options exceed their bounds",
            Self::InvalidRoleOptions => "AWS role configuration is invalid or out of bounds",
            Self::UnresolvedRegion => "AWS region could not be resolved",
            Self::MissingProvider => "AWS credential provider is unavailable",
            Self::MissingTimeSource => "AWS role configuration requires a time source",
            Self::Provider(_) => "AWS credential provider failed",
            Self::InvalidCredentials => "AWS credential provider returned invalid credentials",
            Self::Timeout => "AWS credential resolution exceeded its deadline",
            Self::Busy => "AWS credential refresh admission limit was reached",
            Self::Expired => "AWS credential provider returned expired or expiring credentials",
            Self::CacheUnavailable => "AWS credential cache state is unavailable",
        })
    }
}

impl Error for CredentialError {}

#[derive(Clone, Copy)]
pub(super) enum Failure {
    Provider { retryable: bool },
    Throttled,
    Timeout,
    Busy,
    Expired,
    InvalidCredentials,
    Cache,
}

impl Failure {
    pub(super) fn capture(error: &CredentialError) -> Self {
        match error {
            CredentialError::Provider(_) if error.is_retryable() && error.sts_throttled() => {
                Self::Throttled
            }
            CredentialError::Provider(_) => Self::Provider {
                retryable: error.is_retryable(),
            },
            CredentialError::Timeout => Self::Timeout,
            CredentialError::Busy => Self::Busy,
            CredentialError::Expired => Self::Expired,
            CredentialError::InvalidCredentials => Self::InvalidCredentials,
            CredentialError::InvalidProfile
            | CredentialError::InvalidRegion
            | CredentialError::InvalidCacheOptions
            | CredentialError::InvalidRoleOptions
            | CredentialError::UnresolvedRegion
            | CredentialError::MissingProvider
            | CredentialError::MissingTimeSource
            | CredentialError::CacheUnavailable => Self::Cache,
        }
    }

    pub(super) fn error(self) -> CredentialError {
        match self {
            Self::Provider { retryable: true } => CredentialError::Provider(
                CredentialsError::provider_error("credential provider failed"),
            ),
            Self::Throttled => CredentialError::Provider(CredentialsError::provider_error(
                std::io::Error::other(CREDENTIAL_PROVIDER_THROTTLED),
            )),
            Self::Provider { retryable: false } => {
                CredentialError::Provider(CredentialsError::invalid_configuration(
                    "credential provider is unavailable or invalid",
                ))
            }
            Self::Timeout => CredentialError::Timeout,
            Self::Busy => CredentialError::Busy,
            Self::Expired => CredentialError::Expired,
            Self::InvalidCredentials => CredentialError::InvalidCredentials,
            Self::Cache => CredentialError::CacheUnavailable,
        }
    }
}

const CREDENTIAL_PROVIDER_THROTTLED: &str = "AWS credential provider was throttled";

const STS_THROTTLE_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottledException",
    "TooManyRequestsException",
    "TooManyRequests",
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

const STS_REFUSAL_CODES: &[&str] = &[
    "AccessDenied",
    "AccessDeniedException",
    "InvalidClientTokenId",
    "SignatureDoesNotMatch",
    "UnrecognizedClientException",
    "MissingAuthenticationToken",
    "OptInRequired",
    "ValidationError",
];

const STS_MODELED_REFUSALS: &[&str] = &[
    "MalformedPolicyDocumentException",
    "RegionDisabledException",
];

fn sts_modeled_code(error: &(dyn Error + 'static), codes: &[&str]) -> bool {
    let text = error.to_string();
    let name = text.split_once(':').map_or(text.as_str(), |(name, _)| name);
    codes.contains(&name)
}

fn sts_operation_code(error: &(dyn Error + 'static), codes: &[&str]) -> bool {
    let text = error.to_string();
    text.strip_prefix("unhandled error (")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|code| codes.contains(&code))
}

#[cfg(test)]
mod throttle_tests {
    use super::{CREDENTIAL_PROVIDER_THROTTLED, CredentialError, Failure};
    use aws_credential_types::provider::error::CredentialsError;
    use std::error::Error;
    use std::fmt;

    #[test]
    fn redacted_cache_failures_preserve_the_retry_decision() {
        for (name, error, retryable) in [
            ("busy", CredentialError::Busy, true),
            ("timeout", CredentialError::Timeout, true),
            ("expired", CredentialError::Expired, true),
            ("identity", CredentialError::InvalidCredentials, false),
            ("region", CredentialError::InvalidRegion, false),
            ("cache", CredentialError::CacheUnavailable, false),
            ("profile", CredentialError::InvalidProfile, false),
            ("options", CredentialError::InvalidCacheOptions, false),
            ("role", CredentialError::InvalidRoleOptions, false),
            ("unresolved", CredentialError::UnresolvedRegion, false),
            ("provider", CredentialError::MissingProvider, false),
            ("clock", CredentialError::MissingTimeSource, false),
        ] {
            assert_eq!(error.is_retryable(), retryable, "initial {name}");
            let replayed = Failure::capture(&error).error();
            assert_eq!(replayed.is_retryable(), retryable, "replayed {name}");
        }
    }

    #[derive(Debug)]
    struct UnhandledSts {
        code: &'static str,
        secret: &'static str,
    }

    impl fmt::Display for UnhandledSts {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "unhandled error ({})", self.code)
        }
    }

    impl Error for UnhandledSts {}

    #[derive(Debug)]
    struct ServiceLayer(UnhandledSts);

    impl fmt::Display for ServiceLayer {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("service error")
        }
    }

    impl Error for ServiceLayer {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    fn provider(code: &'static str) -> CredentialError {
        let operation = UnhandledSts {
            code,
            secret: "private-provider-material",
        };
        assert!(
            format!("{operation:?}").contains(operation.secret),
            "fixture must keep the secret where Debug would leak it"
        );
        CredentialError::Provider(CredentialsError::provider_error(ServiceLayer(operation)))
    }

    fn rendered_is_redacted_throttle(error: &CredentialsError) -> bool {
        let rendered = format!("{error} {error:?}");
        if rendered.contains("private-provider-material") {
            return false;
        }
        let mut current = Some(error as &(dyn Error + 'static));
        while let Some(cause) = current {
            if cause.to_string() == CREDENTIAL_PROVIDER_THROTTLED {
                return true;
            }
            current = cause.source();
        }
        false
    }

    #[test]
    fn assume_role_throttling_survives_redaction_as_a_throttle_signal() {
        for code in [
            "Throttling",
            "ThrottlingException",
            "SlowDown",
            "RequestLimitExceeded",
        ] {
            let throttled = provider(code).into_provider();
            assert!(
                rendered_is_redacted_throttle(&throttled),
                "{code} was not preserved as a redacted throttle"
            );
        }
        let denied = provider("AccessDenied").into_provider();
        let rendered = format!("{denied} {denied:?}");
        assert!(!rendered.contains("private-provider-material"));
        assert!(!rendered.contains(CREDENTIAL_PROVIDER_THROTTLED));
        assert!(matches!(denied, CredentialsError::InvalidConfiguration(_)));
    }

    #[test]
    fn refused_assume_role_calls_are_terminal_and_transient_ones_retry() {
        for code in [
            "AccessDenied",
            "InvalidClientTokenId",
            "SignatureDoesNotMatch",
            "ValidationError",
        ] {
            assert!(!provider(code).is_retryable(), "{code} was retryable");
            assert!(
                !Failure::capture(&provider(code)).error().is_retryable(),
                "{code} was cached as retryable"
            );
        }
        for code in [
            "InternalFailure",
            "ServiceUnavailable",
            "ThrottlingException",
        ] {
            assert!(provider(code).is_retryable(), "{code} was terminal");
        }
    }

    #[derive(Debug)]
    struct ModeledSts(&'static str);

    impl fmt::Display for ModeledSts {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str(self.0)
        }
    }

    impl Error for ModeledSts {}

    fn modeled(text: &'static str) -> CredentialError {
        CredentialError::Provider(CredentialsError::provider_error(ModeledSts(text)))
    }

    #[test]
    fn modeled_sts_refusals_are_terminal_with_or_without_a_message() {
        for text in [
            "MalformedPolicyDocumentException",
            "MalformedPolicyDocumentException: the policy is not valid JSON",
            "RegionDisabledException",
            "RegionDisabledException: STS is not activated in this region",
        ] {
            assert!(!modeled(text).is_retryable(), "{text} was retryable");
            assert!(
                !Failure::capture(&modeled(text)).error().is_retryable(),
                "{text} was cached as retryable"
            );
        }
        for text in [
            "ExpiredTokenException: the source session may refresh",
            "dispatch failure: RegionDisabledException",
        ] {
            assert!(modeled(text).is_retryable(), "{text} was terminal");
        }
    }

    #[test]
    fn modeled_sts_throttles_are_classified_with_or_without_a_message() {
        for text in [
            "ThrottlingException",
            "ThrottlingException: Rate exceeded",
            "SlowDown",
            "RequestLimitExceeded: too many requests",
        ] {
            let throttled = modeled(text);
            assert!(throttled.is_retryable(), "{text} was terminal");
            assert!(
                rendered_is_redacted_throttle(&throttled.into_provider()),
                "{text} was not preserved as a throttle"
            );
        }
        assert!(
            modeled("ExpiredTokenException: the source session may refresh").is_retryable(),
            "non-throttle modeled text was treated as a refusal"
        );
    }
}
