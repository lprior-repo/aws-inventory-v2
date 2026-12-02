use aws_credential_types::provider::SharedCredentialsProvider;
use aws_types::{SdkConfig, region::Region};

pub trait CredentialSource: Send + Sync {
    fn region(&self) -> &str;
    fn credentials_provider(&self) -> SharedCredentialsProvider;

    fn sdk_config(&self) -> SdkConfig {
        SdkConfig::builder()
            .region(Region::new(self.region().to_owned()))
            .credentials_provider(self.credentials_provider())
            .build()
    }
}

#[cfg(test)]
pub(crate) struct TestCredentials(String);

#[cfg(test)]
impl TestCredentials {
    pub(crate) fn new(region: &str) -> Self {
        Self(region.to_owned())
    }
}

#[cfg(test)]
impl CredentialSource for TestCredentials {
    fn region(&self) -> &str {
        &self.0
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(aws_credential_types::Credentials::new(
            "FIXTUREKEY",
            "fixture-secret",
            None,
            None,
            "inventory-sweep-test",
        ))
    }
}
