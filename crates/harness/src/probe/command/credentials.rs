use super::super::ProbeError;
use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use inventory_sweep::CredentialSource;

pub(super) struct EnvironmentCredentials {
    region: String,
    credentials: SharedCredentialsProvider,
}

impl EnvironmentCredentials {
    pub(super) fn load(region: String) -> Result<Self, ProbeError> {
        let key = std::env::var("AWS_ACCESS_KEY_ID")
            .map_err(|_| ProbeError::Invalid("probe requires AWS_ACCESS_KEY_ID"))?;
        let secret = std::env::var("AWS_SECRET_ACCESS_KEY")
            .map_err(|_| ProbeError::Invalid("probe requires AWS_SECRET_ACCESS_KEY"))?;
        let token = match std::env::var("AWS_SESSION_TOKEN") {
            Ok(token) => Some(token),
            Err(std::env::VarError::NotPresent) => None,
            Err(_) => return Err(ProbeError::Invalid("AWS_SESSION_TOKEN must be UTF-8")),
        };
        if !valid(&key, &secret, token.as_deref()) {
            return Err(ProbeError::Invalid("probe AWS credentials are invalid"));
        }
        Ok(Self {
            region,
            credentials: SharedCredentialsProvider::new(Credentials::new(
                key,
                secret,
                token,
                None,
                "harness-probe",
            )),
        })
    }
}

impl CredentialSource for EnvironmentCredentials {
    fn region(&self) -> &str {
        &self.region
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        self.credentials.clone()
    }
}
fn visible(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && value.bytes().all(|byte| byte.is_ascii_graphic())
}
fn valid(key: &str, secret: &str, token: Option<&str>) -> bool {
    visible(key, 128)
        && key.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && visible(secret, 128)
        && token.is_none_or(|value| visible(value, 16_384))
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn given_credentials_with_visible_ascii_and_lengths_when_validated_then_accepted() {
        assert!(valid(
            "A".repeat(128).as_str(),
            "s".repeat(128).as_str(),
            Some("t")
        ));
        assert!(valid("A1", "secret", Some("t".repeat(16_384).as_str())));
    }

    #[test]
    fn given_malformed_or_oversized_credentials_when_validated_then_rejected() {
        assert!(!valid("", "secret", None));
        assert!(!valid("A!", "secret", None));
        assert!(!valid("A", "secret\n", None));
        assert!(!valid("A", "s".repeat(129).as_str(), None));
        assert!(!valid("A", "secret", Some("t".repeat(16_385).as_str())));
    }
}
