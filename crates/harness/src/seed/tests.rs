use aws_sdk_cloudcontrol::types::{HandlerErrorCode, OperationStatus, ProgressEvent};

use super::{
    HarnessError, SeededTopic, cloud_control_client, completed_identifier,
    credentials_from_default_profile, fixture_profile_credentials_at, local_seed_config,
    s3_client_with_config, shared_config_for_credentials, topic_report,
};
use serde_json::json;
use std::path::Path;

const PREFIX: &str = "inventory-page-topic";
const NAME: &str = "inventory-page-topic-0";
const IDENTIFIER: &str = "arn:aws:sns:us-east-1:000000000000:inventory-page-topic-0";
type TestResult = Result<(), HarnessError>;

#[test]
fn legacy_seed_requires_a_loopback_endpoint_and_emulator_ca_before_client_setup() -> TestResult {
    let directory =
        tempfile::tempdir().map_err(|error| HarnessError::invalid(error.to_string()))?;
    let ca = directory.path().join("ca.pem");
    std::fs::write(
        &ca,
        b"-----BEGIN CERTIFICATE-----\nfixture\n-----END CERTIFICATE-----\n",
    )
    .map_err(|error| HarnessError::invalid(error.to_string()))?;
    let inner_ca = ca
        .to_str()
        .ok_or_else(|| HarnessError::invalid("fixture CA path is not UTF-8"))?;
    let absent = super::local_seed_config(None, Some(inner_ca), Some("us-east-1"))
        .err()
        .map(|error| error.to_string());
    assert_eq!(
        absent.as_deref(),
        Some("seed requires loopback AWS_ENDPOINT_URL from the emulator")
    );
    let remote = super::local_seed_config(
        Some("https://s3.us-east-1.amazonaws.com:443"),
        Some(inner_ca),
        Some("us-east-1"),
    )
    .err()
    .map(|error| error.to_string());
    assert!(remote.is_some_and(|error| error.contains("seed endpoint must be loopback")));
    let local = super::local_seed_config(
        Some("https://127.0.0.1:12345"),
        Some(inner_ca),
        Some("us-east-1"),
    )?;
    assert_eq!(local.endpoint(), "https://127.0.0.1:12345");
    assert_eq!(
        local.ca_bundle().len(),
        std::fs::read(Path::new(inner_ca))
            .map_err(|error| HarnessError::invalid(error.to_string()))?
            .len()
    );
    Ok(())
}

#[tokio::test]
async fn legacy_seed_builds_pinned_sdk_clients_with_fixture_credentials_and_tls() -> TestResult {
    let directory =
        tempfile::tempdir().map_err(|error| HarnessError::invalid(error.to_string()))?;
    let ca = directory.path().join("ca.pem");
    let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])
        .map_err(|error| HarnessError::invalid(error.to_string()))?;
    std::fs::write(&ca, certificate.cert.pem())
        .map_err(|error| HarnessError::invalid(error.to_string()))?;
    let endpoint = "https://127.0.0.1:12345";
    let config = local_seed_config(Some(endpoint), ca.to_str(), Some("us-east-1"))?;
    let credential_file = directory.path().join("credentials");
    std::fs::write(
        &credential_file,
        "[default]\naws_access_key_id = FIXTURE_ACCESS\naws_secret_access_key = FIXTURE_SECRET\n",
    )
    .map_err(|error| HarnessError::invalid(error.to_string()))?;
    let credentials = fixture_profile_credentials_at(&credential_file)?;
    let shared = shared_config_for_credentials(&config, credentials).await?;
    let cloud_control = cloud_control_client(&config, &shared);
    let s3 = s3_client_with_config(&config, &shared);
    assert_eq!(config.endpoint(), endpoint);
    drop((cloud_control, s3));
    Ok(())
}

#[test]
fn legacy_seed_credentials_accept_only_static_default_fixture_keys() -> TestResult {
    assert!(
        credentials_from_default_profile(
            "[default]\naws_access_key_id=FIXTURE_ACCESS\naws_secret_access_key=FIXTURE_SECRET\n"
        )
        .is_ok()
    );
    assert!(
        credentials_from_default_profile(
            "[default]\ncredential_process=aws configure export-credentials\n"
        )
        .is_err()
    );
    assert!(credentials_from_default_profile(
        "[default]\naws_access_key_id=FIXTURE_ACCESS\naws_secret_access_key=FIXTURE_SECRET\naws_session_token=ambient\n"
    )
    .is_err());
    Ok(())
}

#[test]
fn given_provider_id_differs_when_listed_then_requested_name_is_retained() -> TestResult {
    let topics = [SeededTopic {
        name: NAME.to_owned(),
        identifier: IDENTIFIER.to_owned(),
    }];

    let report = topic_report(PREFIX, &topics, vec![IDENTIFIER.to_owned()])?;

    assert_eq!(
        report,
        json!({"prefix": PREFIX, "topics": [NAME], "listed": [IDENTIFIER]})
    );
    Ok(())
}

#[test]
fn given_success_when_completed_then_exact_provider_identifier_is_returned() -> TestResult {
    let event = ProgressEvent::builder()
        .operation_status(OperationStatus::Success)
        .identifier(IDENTIFIER)
        .build();

    let identifier = completed_identifier(&event)?;

    assert_eq!(identifier, Some(IDENTIFIER));
    Ok(())
}

#[test]
fn given_only_requested_name_listed_when_reported_then_provider_id_is_missing() {
    let topics = [SeededTopic {
        name: NAME.to_owned(),
        identifier: "opaque-provider-id".to_owned(),
    }];

    let error = topic_report(PREFIX, &topics, vec![NAME.to_owned()])
        .err()
        .map(|error| error.to_string());

    assert_eq!(
        error.as_deref(),
        Some(
            "seeded topic inventory-page-topic-0 (opaque-provider-id) is not listed by the emulator"
        )
    );
}

#[test]
fn given_same_suffix_when_foreign_identifier_listed_then_report_rejects_it() {
    let topics = [SeededTopic {
        name: NAME.to_owned(),
        identifier: IDENTIFIER.to_owned(),
    }];

    let foreign = "arn:aws:sns:us-east-1:111111111111:inventory-page-topic-0";
    let error = topic_report(PREFIX, &topics, vec![foreign.to_owned()])
        .err()
        .map(|error| error.to_string());

    assert_eq!(
        error.as_deref(),
        Some(concat!(
            "seeded topic inventory-page-topic-0 ",
            "(arn:aws:sns:us-east-1:000000000000:inventory-page-topic-0) ",
            "is not listed by the emulator"
        ))
    );
}

#[test]
fn given_success_without_identifier_when_completed_then_seed_fails() {
    let event = ProgressEvent::builder()
        .operation_status(OperationStatus::Success)
        .build();

    let error = completed_identifier(&event)
        .err()
        .map(|error| error.to_string());

    assert_eq!(
        error.as_deref(),
        Some("Cloud Control create succeeded without a resource identifier")
    );
}

#[test]
fn given_success_with_empty_identifier_when_completed_then_seed_fails() {
    let event = ProgressEvent::builder()
        .operation_status(OperationStatus::Success)
        .identifier("")
        .build();

    let error = completed_identifier(&event)
        .err()
        .map(|error| error.to_string());

    assert_eq!(
        error.as_deref(),
        Some("Cloud Control create succeeded without a resource identifier")
    );
}

#[test]
fn given_failed_create_with_identifier_when_completed_then_failure_is_preserved() {
    let event = ProgressEvent::builder()
        .operation_status(OperationStatus::Failed)
        .identifier("opaque-provider-id")
        .error_code(HandlerErrorCode::AccessDenied)
        .build();

    let error = completed_identifier(&event)
        .err()
        .map(|error| error.to_string());

    assert_eq!(
        error.as_deref(),
        Some("Cloud Control create failed: Some(AccessDenied)")
    );
}

#[test]
fn given_nonterminal_identifier_when_completed_then_seed_still_waits() -> TestResult {
    [OperationStatus::Pending, OperationStatus::InProgress]
        .into_iter()
        .try_for_each(|status| {
            let event = ProgressEvent::builder()
                .operation_status(status)
                .identifier("opaque-provider-id")
                .build();

            assert_eq!(completed_identifier(&event)?, None);
            Ok(())
        })
}

#[test]
fn given_name_valued_id_when_listed_then_exact_identity_is_accepted() -> TestResult {
    let topics = [SeededTopic {
        name: NAME.to_owned(),
        identifier: NAME.to_owned(),
    }];

    let report = topic_report(PREFIX, &topics, vec![NAME.to_owned()])?;

    assert_eq!(
        report,
        json!({"prefix": PREFIX, "topics": [NAME], "listed": [NAME]})
    );
    Ok(())
}
