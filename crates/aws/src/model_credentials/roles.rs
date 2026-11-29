use super::{CredentialCacheOptions, CredentialError, ProfileCredentials, bounded_config, options};
use aws_config::sts::AssumeRoleProvider;
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_types::{SdkConfig, region::Region};
use std::{fmt, time::Duration};

#[derive(Clone)]
pub struct RoleCredentialsOptions {
    pub role_arn: String,
    pub sts_region: String,
    pub session_name: String,
    pub external_id: Option<String>,
    pub duration_seconds: u32,
}

impl fmt::Debug for RoleCredentialsOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RoleCredentialsOptions")
            .field("sts_region", &self.sts_region)
            .field("role_arn", &"[REDACTED]")
            .field("session_name", &"[REDACTED]")
            .field("external_id_present", &self.external_id.is_some())
            .field("duration_seconds", &self.duration_seconds)
            .finish()
    }
}

impl RoleCredentialsOptions {
    pub fn validate(&self) -> Result<(), CredentialError> {
        options::validate_region(&self.sts_region)?;
        validate_arn(&self.role_arn)?;
        if !(2..=64).contains(&self.session_name.len())
            || !self.session_name.bytes().all(role_character)
            || !(900..=3_600).contains(&self.duration_seconds)
            || self.external_id.as_ref().is_some_and(|value| {
                !(2..=1_224).contains(&value.len())
                    || !value
                        .bytes()
                        .all(|byte| role_character(byte) || matches!(byte, b':' | b'/'))
            })
        {
            return Err(CredentialError::InvalidRoleOptions);
        }
        Ok(())
    }
}

impl ProfileCredentials {
    #[tracing::instrument(level = "debug", skip_all, name = "credentials.configure_role")]
    pub async fn load_role(
        base: &SdkConfig,
        role: &RoleCredentialsOptions,
        options: CredentialCacheOptions,
    ) -> Result<Self, CredentialError> {
        options.validate()?;
        role.validate()?;
        if base.credentials_provider().is_none() {
            return Err(CredentialError::MissingProvider);
        }
        if base.time_source().is_none() {
            return Err(CredentialError::MissingTimeSource);
        }
        let config = bounded_config(
            base.to_builder()
                .region(Region::new(role.sts_region.clone()))
                .build(),
            options,
        );
        let mut builder = AssumeRoleProvider::builder(&role.role_arn)
            .configure(&config)
            .region(Region::new(role.sts_region.clone()))
            .session_name(&role.session_name)
            .session_length(Duration::from_secs(u64::from(role.duration_seconds)));
        if let Some(external_id) = &role.external_id {
            builder = builder.external_id(external_id);
        }
        let provider = tokio::time::timeout(options.configuration_timeout, builder.build())
            .await
            .map_err(|_| CredentialError::Timeout)?;
        Self::from_config_with_options(
            config
                .to_builder()
                .credentials_provider(SharedCredentialsProvider::new(provider))
                .build(),
            options,
        )
    }
}

fn validate_arn(arn: &str) -> Result<(), CredentialError> {
    if arn.len() > 2_048 {
        return Err(CredentialError::InvalidRoleOptions);
    }
    let mut fields = arn.splitn(6, ':');
    if fields.next() != Some("arn")
        || !fields.next().is_some_and(valid_partition)
        || fields.next() != Some("iam")
        || fields.next() != Some("")
        || !fields.next().is_some_and(|account| {
            account.len() == 12 && account.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(CredentialError::InvalidRoleOptions);
    }
    let path = fields
        .next()
        .and_then(|value| value.strip_prefix("role/"))
        .ok_or(CredentialError::InvalidRoleOptions)?;
    validate_path(path)
}

fn valid_partition(value: &str) -> bool {
    matches!(
        value,
        "aws"
            | "aws-cn"
            | "aws-us-gov"
            | "aws-iso"
            | "aws-iso-b"
            | "aws-iso-e"
            | "aws-iso-f"
            | "aws-eusc"
    )
}

fn validate_path(path: &str) -> Result<(), CredentialError> {
    if path.is_empty()
        || path.len() > 575
        || !path
            .bytes()
            .all(|byte| role_character(byte) || byte == b'/')
        || path
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || path.rsplit('/').next().is_none_or(|name| name.len() > 64)
        || path
            .rsplit_once('/')
            .is_some_and(|(prefix, _)| prefix.len().saturating_add(2) > 512)
    {
        return Err(CredentialError::InvalidRoleOptions);
    }
    Ok(())
}

fn role_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'=' | b',' | b'.' | b'@' | b'-')
}
