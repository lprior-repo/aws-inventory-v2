use super::super::ProbeError;
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_credential_types::Credentials;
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
        if key.trim().is_empty() || secret.trim().is_empty() {
            return Err(ProbeError::Invalid(
                "probe AWS credentials must be nonempty",
            ));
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
