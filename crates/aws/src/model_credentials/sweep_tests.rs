use super::*;
use aws_credential_types::Credentials;
use aws_credential_types::provider::error::CredentialsError;
use inventory_sweep::CredentialSource;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn profile(access_key: &str) -> Result<ProfileCredentials, CredentialError> {
    ProfileCredentials::from_config(
        aws_types::SdkConfig::builder()
            .credentials_provider(SharedCredentialsProvider::new(Credentials::new(
                access_key,
                "private-test-secret",
                None,
                None,
                "sweep-contract",
            )))
            .region(aws_types::region::Region::new("us-east-2"))
            .build(),
    )
}

#[tokio::test]
async fn given_profile_when_sweep_requests_provider_then_region_and_sdk_credentials_are_available()
-> TestResult {
    let profile = profile("TESTACCESS")?;
    assert_eq!(CredentialSource::region(&profile), "us-east-2");
    let provider = CredentialSource::credentials_provider(&profile);
    let credentials = provider.provide_credentials().await?;
    let debug = format!("{credentials:?}");
    assert!(!debug.contains("private-test-secret"));
    assert!(debug.contains("** redacted **"));
    Ok(())
}

#[tokio::test]
async fn given_invalid_provider_credentials_when_sweep_resolves_provider_then_failure_is_redacted()
-> TestResult {
    let profile = profile("")?;
    let provider = CredentialSource::credentials_provider(&profile);
    let failure = provider
        .provide_credentials()
        .await
        .err()
        .ok_or("invalid credentials were accepted")?;
    assert!(matches!(failure, CredentialsError::InvalidConfiguration(_)));
    assert!(!format!("{failure:?}").contains("private-test-secret"));
    Ok(())
}
