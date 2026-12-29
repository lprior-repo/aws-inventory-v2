#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::iac::terraform_coverage::{
    CoverageFailure, StateFileEvidence, TerraformCoverage, UnobservedReason, classify_state_source,
};
use inventory_assessment::iac::terraform_state::{TfCapturedState, TfResourceLookup, TfStateError};

const TERRAFORM_STATE: &[u8] = br#"{
    "version": 4,
    "terraform_version": "1.9.0",
    "serial": 17,
    "lineage": "terraform-lineage-aii21",
    "outputs": {},
    "resources": [{
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "logs",
        "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
        "instances": [{"schema_version": 0, "attributes": {"id": "terraform-bucket"}}]
    }]
}"#;

const OPENTOFU_STATE: &[u8] = br#"{
    "version": 4,
    "terraform_version": "1.8.0",
    "serial": 23,
    "lineage": "opentofu-lineage-aii21",
    "outputs": {},
    "resources": [{
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "logs",
        "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"]",
        "instances": [{"schema_version": 0, "attributes": {"id": "opentofu-bucket"}}]
    }]
}"#;

fn assert_single_resource(
    coverage: &TerraformCoverage,
    serial: u64,
    lineage: &str,
    provider: &str,
    id: &str,
) {
    let TerraformCoverage::Complete(captured) = coverage else {
        panic!("valid supplied state must have complete coverage");
    };
    let state = captured.state();
    assert_eq!(state.version(), 4);
    assert_eq!(state.serial(), serial);
    assert_eq!(state.lineage(), lineage);
    let [resource] = state.resources() else {
        panic!("expected exactly one retained resource");
    };
    assert_eq!(resource.address(), "aws_s3_bucket.logs");
    assert_eq!(resource.provider(), provider);
    assert_eq!(resource.id().map(String::as_str), Some(id));
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.logs"),
        TfResourceLookup::Managed(found) if found == resource
    ));
}

#[test]
fn terraform_and_opentofu_state_artifacts_are_fully_ingested() {
    let terraform = classify_state_source(StateFileEvidence::Readable(TERRAFORM_STATE));
    assert_single_resource(
        &terraform,
        17,
        "terraform-lineage-aii21",
        "registry.terraform.io/hashicorp/aws",
        "terraform-bucket",
    );

    let opentofu = classify_state_source(StateFileEvidence::Readable(OPENTOFU_STATE));
    assert_single_resource(
        &opentofu,
        23,
        "opentofu-lineage-aii21",
        "registry.opentofu.org/hashicorp/aws",
        "opentofu-bucket",
    );
}

#[test]
fn supplied_empty_state_is_complete_but_missing_or_failed_evidence_is_not_empty() {
    let empty = br#"{"version":4,"serial":0,"lineage":"empty-lineage-aii21","resources":[]}"#;
    let complete = classify_state_source(StateFileEvidence::Readable(empty));
    let TerraformCoverage::Complete(captured) = &complete else {
        panic!("a supplied valid empty state must have complete coverage");
    };
    assert_eq!(captured.state().version(), 4);
    assert_eq!(captured.state().serial(), 0);
    assert_eq!(captured.state().lineage(), "empty-lineage-aii21");
    assert!(captured.state().resources().is_empty());

    assert_eq!(
        classify_state_source(StateFileEvidence::NotSupplied),
        TerraformCoverage::Unobserved(UnobservedReason::NotSupplied),
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Absent),
        TerraformCoverage::Unobserved(UnobservedReason::FileAbsent),
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Unreadable),
        TerraformCoverage::Failed(CoverageFailure::ReadFailed),
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(b"{")),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState,)),
    );
}

#[test]
fn sensitive_output_and_resource_values_are_not_retained_or_rendered() {
    let artifact = br#"{
        "version": 4,
        "serial": 31,
        "lineage": "sensitive-lineage-aii21",
        "outputs": {
            "db_password": {
                "value": "aii21-output-secret-7d29c4",
                "type": "string",
                "sensitive": true
            }
        },
        "resources": [{
            "mode": "managed",
            "type": "aws_db_instance",
            "name": "primary",
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [{
                "schema_version": 0,
                "attributes": {
                    "id": "db-primary",
                    "password": "aii21-resource-secret-52b8e1"
                },
                "sensitive_attributes": [[{"type": "get_attr", "value": "password"}]]
            }]
        }]
    }"#;

    let coverage = classify_state_source(StateFileEvidence::Readable(artifact));
    let TerraformCoverage::Complete(captured) = &coverage else {
        panic!("valid Terraform state with sensitive values must be completely ingested");
    };
    assert_eq!(captured.state().serial(), 31);
    assert_eq!(captured.state().lineage(), "sensitive-lineage-aii21");
    assert!(matches!(
        captured.state().resources(),
        [resource]
            if resource.address() == "aws_db_instance.primary"
                && resource.id().map(String::as_str) == Some("db-primary")
    ));
    let rendered_coverage = format!("{coverage:?}");
    let rendered_parse = format!("{:?}", TfCapturedState::parse(artifact));
    for rendered in [rendered_coverage, rendered_parse] {
        assert!(!rendered.contains("aii21-output-secret-7d29c4"));
        assert!(!rendered.contains("aii21-resource-secret-52b8e1"));
        assert!(!rendered.contains("password"));
    }
}

#[test]
fn duplicate_resource_identity_fails_after_success_without_partial_publication() {
    let accepted = classify_state_source(StateFileEvidence::Readable(TERRAFORM_STATE));
    assert_single_resource(
        &accepted,
        17,
        "terraform-lineage-aii21",
        "registry.terraform.io/hashicorp/aws",
        "terraform-bucket",
    );

    let duplicate = br#"{
        "version": 4,
        "serial": 18,
        "lineage": "duplicate-lineage-aii21",
        "resources": [
            {"mode":"managed","type":"aws_s3_bucket","name":"logs","provider":"hashicorp/aws","instances":[{"id":"bucket-one"}]},
            {"mode":"managed","type":"aws_s3_bucket","name":"logs","provider":"hashicorp/aws","instances":[{"id":"bucket-two"}]}
        ]
    }"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(duplicate)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity,)),
    );

    let recovery = br#"{"version":4,"serial":19,"lineage":"recovered-lineage-aii21","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"recovered","provider":"registry.terraform.io/hashicorp/aws","instances":[{"id":"recovered-bucket"}]}]}"#;
    let recovered = classify_state_source(StateFileEvidence::Readable(recovery));
    let TerraformCoverage::Complete(captured) = &recovered else {
        panic!("a distinct valid artifact after rejection must recover to complete coverage");
    };
    assert_eq!(captured.state().serial(), 19);
    assert_eq!(captured.state().lineage(), "recovered-lineage-aii21");
    assert!(matches!(
        captured.state().resources(),
        [resource]
            if resource.address() == "aws_s3_bucket.recovered"
                && resource.id().map(String::as_str) == Some("recovered-bucket")
    ));
    assert_ne!(recovered, accepted);
}

#[test]
fn malformed_opentofu_version_after_terraform_success_does_not_reuse_prior_state() {
    let accepted = classify_state_source(StateFileEvidence::Readable(TERRAFORM_STATE));
    assert_single_resource(
        &accepted,
        17,
        "terraform-lineage-aii21",
        "registry.terraform.io/hashicorp/aws",
        "terraform-bucket",
    );

    let malformed_opentofu = br#"{
        "version": "4",
        "terraform_version": "1.8.0",
        "serial": 24,
        "lineage": "malformed-opentofu-version-aii21",
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "logs",
            "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"]",
            "instances": [{"schema_version": 0, "attributes": {"id": "bad-version-bucket"}}]
        }]
    }"#;
    let failed = classify_state_source(StateFileEvidence::Readable(malformed_opentofu));
    assert_eq!(
        failed,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState,)),
    );
    assert_ne!(failed, accepted);
}

#[test]
fn malformed_input_after_success_fails_and_a_later_valid_artifact_recovers() {
    let accepted = classify_state_source(StateFileEvidence::Readable(OPENTOFU_STATE));
    assert_single_resource(
        &accepted,
        23,
        "opentofu-lineage-aii21",
        "registry.opentofu.org/hashicorp/aws",
        "opentofu-bucket",
    );

    let secret = "aii21-failed-output-secret-6f30a2";
    let partial = format!(
        r#"{{"version":4,"serial":24,"lineage":"bad","outputs":{{"private":{{"value":"{secret}","type":"string","sensitive":true}}}},"resources":["partial"]}}"#,
    );
    let failed = classify_state_source(StateFileEvidence::Readable(partial.as_bytes()));
    assert_eq!(
        failed,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState,)),
    );
    assert!(!format!("{failed:?}").contains(secret));

    let recovered = classify_state_source(StateFileEvidence::Readable(TERRAFORM_STATE));
    assert_single_resource(
        &recovered,
        17,
        "terraform-lineage-aii21",
        "registry.terraform.io/hashicorp/aws",
        "terraform-bucket",
    );
    assert_ne!(recovered, accepted);
}
