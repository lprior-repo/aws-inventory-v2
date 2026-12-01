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
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Provider(
                CredentialsError::InvalidConfiguration(_)
                | CredentialsError::CredentialsNotLoaded(_),
            ) => false,
            Self::Provider(_) | Self::Timeout | Self::Busy | Self::Expired => true,
            _ => false,
        }
    }

    pub(super) fn into_provider(self) -> CredentialsError {
        if self.is_retryable() {
            CredentialsError::provider_error(self.to_string())
        } else {
            CredentialsError::invalid_configuration(self.to_string())
        }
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
    Timeout,
    Expired,
    InvalidCredentials,
    Cache,
}

impl Failure {
    pub(super) fn capture(error: &CredentialError) -> Self {
        match error {
            CredentialError::Provider(_) => Self::Provider {
                retryable: error.is_retryable(),
            },
            CredentialError::Timeout => Self::Timeout,
            CredentialError::Expired => Self::Expired,
            CredentialError::InvalidCredentials => Self::InvalidCredentials,
            _ => Self::Cache,
        }
    }

    pub(super) fn error(self) -> CredentialError {
        match self {
            Self::Provider { retryable: true } => CredentialError::Provider(
                CredentialsError::provider_error("credential provider failed"),
            ),
            Self::Provider { retryable: false } => {
                CredentialError::Provider(CredentialsError::invalid_configuration(
                    "credential provider is unavailable or invalid",
                ))
            }
            Self::Timeout => CredentialError::Timeout,
            Self::Expired => CredentialError::Expired,
            Self::InvalidCredentials => CredentialError::InvalidCredentials,
            Self::Cache => CredentialError::CacheUnavailable,
        }
    }
}
