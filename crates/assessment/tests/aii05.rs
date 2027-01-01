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
    CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
};
use inventory_assessment::iac::terraform_state::{
    DeposedKey, TfCapturedState, TfInstanceKey, TfMode, TfResource, TfResourceLookup, TfState,
    TfStateError, parse_tf_state,
};
use serde_json::json;

#[path = "aii05/cty_numbers.rs"]
mod cty_numbers;
#[path = "aii05/identity_addresses.rs"]
mod identity_addresses;
#[path = "aii05/identity_edges.rs"]
mod identity_edges;
#[path = "aii05/identity_values.rs"]
mod identity_values;
#[path = "aii05/limits.rs"]
mod limits;
#[path = "aii05/parser_boundaries.rs"]
mod parser_boundaries;
#[path = "aii05/printable.rs"]
mod printable;
#[path = "aii05/property_cases.rs"]
mod property_cases;
#[path = "aii05/provider_edges.rs"]
mod provider_edges;
#[path = "aii05/provider_scopes.rs"]
mod provider_scopes;
#[path = "aii05/retained_budget.rs"]
mod retained_budget;
#[path = "aii05/state_checks.rs"]
mod state_checks;
#[path = "aii05/state_failures.rs"]
mod state_failures;
#[path = "aii05/writer_compat.rs"]
mod writer_compat;

const ACCEPTED: &[u8] = br#"{
    "version": 4,
    "terraform_version": "1.9.0",
    "serial": 7,
    "lineage": "L",
    "outputs": {
        "db_password": {"value": "super-secret-output", "type": "string", "sensitive": true}
    },
    "resources": [{
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "b",
        "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
        "instances": [{
            "index_key": 0,
            "schema_version": 0,
            "attributes": {
                "id": "b-1",
                "bucket": "b",
                "secret_access_key": "super-secret-attribute"
            },
            "sensitive_attributes": [[{"type": "get_attr", "value": "secret_access_key"}]]
        }],
        "sensitive_values": {"secret_access_key": "super-secret-attribute"}
    }]
}"#;

fn validated_state() -> TfState {
    parse_tf_state(ACCEPTED).expect("accepted state fixture parses")
}

fn assert_state_header(state: &TfState, version: u64, serial: u64, lineage: &str) {
    assert_eq!(state.version(), version);
    assert_eq!(state.serial(), serial);
    assert_eq!(state.lineage(), lineage);
}

fn resource_identity_matches(
    resource: &TfResource,
    address: &str,
    provider: &str,
    resource_type: &str,
    mode: TfMode,
    instance_key: Option<&TfInstanceKey>,
    id: Option<&str>,
    deposed: Option<&str>,
) -> bool {
    resource.address() == address
        && resource.provider() == provider
        && resource.resource_type() == resource_type
        && resource.mode() == mode
        && resource.instance_key() == instance_key
        && resource.id().map(String::as_str) == id
        && resource.deposed().map(DeposedKey::as_str) == deposed
}

fn assert_resource_identity(
    resource: &TfResource,
    address: &str,
    provider: &str,
    resource_type: &str,
    mode: TfMode,
    instance_key: Option<TfInstanceKey>,
    id: Option<&str>,
    deposed: Option<&str>,
) {
    assert!(resource_identity_matches(
        resource,
        address,
        provider,
        resource_type,
        mode,
        instance_key.as_ref(),
        id,
        deposed,
    ));
}

type ExpectedResourceIdentity<'a> = (
    &'a str,
    &'a str,
    &'a str,
    TfMode,
    Option<TfInstanceKey>,
    Option<&'a str>,
    Option<&'a str>,
);

fn assert_state_identities(
    state: &TfState,
    version: u64,
    serial: u64,
    lineage: &str,
    expected: &[ExpectedResourceIdentity<'_>],
) {
    assert_state_header(state, version, serial, lineage);
    assert_eq!(state.resources().len(), expected.len());
    for (resource, (address, provider, resource_type, mode, instance_key, id, deposed)) in
        state.resources().iter().zip(expected)
    {
        assert_resource_identity(
            resource,
            address,
            provider,
            resource_type,
            *mode,
            instance_key.clone(),
            *id,
            *deposed,
        );
    }
}

fn accepted_state() -> Result<TfState, TfStateError> {
    parse_tf_state(ACCEPTED)
}

fn filled(character: &str, count: usize) -> String {
    character.repeat(count)
}

fn long_module(last_name_len: usize) -> String {
    format!(
        "module.{}.module.{}.module.{}.module.{}",
        filled("a", 256),
        filled("b", 256),
        filled("c", 256),
        filled("d", last_name_len),
    )
}

fn encode_state(resource: serde_json::Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [resource],
    }))
    .map_err(|error| error.to_string())
}

fn encode_document(document: serde_json::Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&document).map_err(|error| error.to_string())
}

fn single_managed_state(provider: &str) -> TfState {
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "b",
            "provider": provider,
            "instances": [{"id": "b-1"}],
        }],
    }))
    .expect("single resource fixture serializes");
    parse_tf_state(&bytes).expect("single resource fixture parses")
}

fn expect_parsed(result: Result<TfState, TfStateError>, expected: TfState) -> Result<(), String> {
    match result {
        Ok(actual) if actual == expected => Ok(()),
        Ok(_) => Err("parsed state differed from the expected state".to_owned()),
        Err(error) => Err(format!("expected accepted state, got {error:?}")),
    }
}

fn expect_error_after_success(bytes: &[u8], expected: TfStateError) -> Result<(), String> {
    expect_parsed(accepted_state(), validated_state())?;
    match parse_tf_state(bytes) {
        Ok(_) => Err(format!("expected {expected:?}, but parsing succeeded")),
        Err(actual) if actual == expected => expect_parsed(accepted_state(), validated_state()),
        Err(actual) => Err(format!("expected {expected:?}, got {actual:?}")),
    }
}

fn assert_public_failure_recovers_projection(
    invalid: &[u8],
    expected: TfStateError,
    accepted: &TerraformCoverage,
) {
    assert_eq!(parse_tf_state(invalid), Err(expected.clone()));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(invalid)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(expected))
    );
    let recovered = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    assert_eq!(&recovered, accepted);
    assert!(matches!(
        &recovered,
        TerraformCoverage::Complete(captured)
            if captured.state() == &validated_state()
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.b[0]"),
                    TfResourceLookup::Managed(resource)
                        if resource.id().map(String::as_str) == Some("b-1")
                )
    ));
}

#[test]
fn parse_tf_state_retains_exact_managed_identity() {
    let state = accepted_state().expect("valid state parses");
    assert_eq!(state, validated_state());
    assert_state_header(&state, 4, 7, "L");
    assert_eq!(state.resources().len(), 1);
    assert_resource_identity(
        &state.resources()[0],
        "aws_s3_bucket.b[0]",
        "registry.terraform.io/hashicorp/aws",
        "aws_s3_bucket",
        TfMode::Managed,
        Some(TfInstanceKey::Index(0)),
        Some("b-1"),
        None,
    );
}

#[test]
fn public_writer_version_parity_rejects_signed_overflow_and_replays() -> Result<(), String> {
    for writer_version in ["v1.10.0", "1.10.0-01"] {
        let bytes = encode_document(json!({
            "version": 4,
            "terraform_version": writer_version,
            "serial": 7,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "b",
                "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                "instances": [{"index_key": 0, "attributes": {"id": "b-1"}}],
            }],
        }))?;
        let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
        assert_state_identities(
            &parsed,
            4,
            7,
            "L",
            &[(
                "aws_s3_bucket.b[0]",
                "registry.terraform.io/hashicorp/aws",
                "aws_s3_bucket",
                TfMode::Managed,
                Some(TfInstanceKey::Index(0)),
                Some("b-1"),
                None,
            )],
        );
        let captured = TfCapturedState::parse(&bytes).map_err(|error| error.to_string())?;
        assert_eq!(captured.state(), &parsed, "{writer_version}");
        let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
        assert!(
            matches!(
                &coverage,
                TerraformCoverage::Complete(complete_captured)
                    if complete_captured.state() == &parsed
                    && matches!(
                        complete_captured.lookup_resource("aws_s3_bucket.b[0]"),
                        TfResourceLookup::Managed(resource)
                            if resource.address() == "aws_s3_bucket.b[0]"
                                && resource.provider() == "registry.terraform.io/hashicorp/aws"
                                && resource.id().map(String::as_str) == Some("b-1")
                    )
            ),
            "{writer_version}: {coverage:?}"
        );
    }

    let invalid = encode_document(json!({
        "version": 4,
        "terraform_version": "9223372036854775808.0.0",
        "serial": 7,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "b",
            "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
            "instances": [{"index_key": 0, "attributes": {"id": "b-1"}}],
        }],
    }))?;
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    assert_public_failure_recovers_projection(&invalid, TfStateError::MalformedState, &accepted);
    Ok(())
}

#[test]
fn deposed_keyed_managed_and_data_identities_remain_exact_and_distinct() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 9,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_s3_bucket", "name": "b",
                "provider": "hashicorp/aws",
                "instances": [
                    {"index_key": 0, "deposed": "deadbeef", "attributes": {"id": "old-bucket"}},
                    {"index_key": 0, "attributes": {"id": "active-bucket"}},
                ],
            },
            {
                "mode": "data", "type": "aws_s3_bucket", "name": "b",
                "provider": "hashicorp/aws",
                "instances": [{"index_key": "lookup", "attributes": {"id": "data-bucket"}}],
            },
        ],
    }))?;
    let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
    assert_state_identities(
        &parsed,
        4,
        9,
        "L",
        &[
            (
                "aws_s3_bucket.b[0]",
                "hashicorp/aws",
                "aws_s3_bucket",
                TfMode::Managed,
                Some(TfInstanceKey::Index(0)),
                Some("old-bucket"),
                Some("deadbeef"),
            ),
            (
                "aws_s3_bucket.b[0]",
                "hashicorp/aws",
                "aws_s3_bucket",
                TfMode::Managed,
                Some(TfInstanceKey::Index(0)),
                Some("active-bucket"),
                None,
            ),
            (
                "data.aws_s3_bucket.b[\"lookup\"]",
                "hashicorp/aws",
                "aws_s3_bucket",
                TfMode::DataSource,
                Some(TfInstanceKey::Key("lookup".to_owned())),
                Some("data-bucket"),
                None,
            ),
        ],
    );
    let captured = TfCapturedState::parse(&bytes).map_err(|error| error.to_string())?;
    assert_eq!(captured.state(), &parsed);
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.b[0]"),
        TfResourceLookup::Managed(resource)
            if resource.mode() == TfMode::Managed
                && resource.address() == "aws_s3_bucket.b[0]"
                && resource.deposed().is_none()
                && resource.instance_key() == Some(&TfInstanceKey::Index(0))
                && resource.id().map(String::as_str) == Some("active-bucket")
    ));
    assert!(matches!(
        captured.lookup_resource("data.aws_s3_bucket.b[\"lookup\"]"),
        TfResourceLookup::DataSource(resource)
            if resource.mode() == TfMode::DataSource
                && resource.address() == "data.aws_s3_bucket.b[\"lookup\"]"
                && resource.deposed().is_none()
                && resource.instance_key() == Some(&TfInstanceKey::Key("lookup".to_owned()))
                && resource.id().map(String::as_str) == Some("data-bucket")
    ));
    let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
    assert!(matches!(
        &coverage,
        TerraformCoverage::Complete(complete_captured)
            if complete_captured.state().version() == 4
                && complete_captured.state().serial() == 9
                && complete_captured.state().lineage() == "L"
                && complete_captured.state().resources().len() == 3
                && complete_captured.state().resources()[0].id().map(String::as_str) == Some("old-bucket")
                && complete_captured.state().resources()[0].deposed().map(DeposedKey::as_str) == Some("deadbeef")
                && complete_captured.state().resources()[1].id().map(String::as_str) == Some("active-bucket")
                && complete_captured.state().resources()[2].mode() == TfMode::DataSource
                && complete_captured.state().resources()[2].id().map(String::as_str) == Some("data-bucket")
                && matches!(
                    complete_captured.lookup_resource("aws_s3_bucket.b[0]"),
                    TfResourceLookup::Managed(resource)
                        if resource.deposed().is_none() && resource.id().map(String::as_str) == Some("active-bucket")
                )
                && matches!(
                    complete_captured.lookup_resource("data.aws_s3_bucket.b[\"lookup\"]"),
                    TfResourceLookup::DataSource(resource)
                        if resource.mode() == TfMode::DataSource
                            && resource.id().map(String::as_str) == Some("data-bucket")
                )
    ));
    Ok(())
}

#[test]
fn captured_state_lookup_preserves_absent_data_and_managed_identities() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_s3_bucket", "name": "b",
                "provider": "hashicorp/aws", "instances": [{"index_key": 0, "id": "b-1"}],
            },
            {
                "mode": "data", "type": "aws_s3_bucket", "name": "b",
                "provider": "hashicorp/aws", "instances": [{"index_key": "lookup", "id": "b-2"}],
            },
        ],
    }))?;
    let captured = TfCapturedState::parse(&bytes).map_err(|error| error.to_string())?;
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.b[0]"),
        TfResourceLookup::Managed(resource)
            if resource.mode() == TfMode::Managed
                && resource.address() == "aws_s3_bucket.b[0]"
                && resource.provider() == "hashicorp/aws"
                && resource.id().map(String::as_str) == Some("b-1")
    ));
    assert!(matches!(
        captured.lookup_resource("data.aws_s3_bucket.b[\"lookup\"]"),
        TfResourceLookup::DataSource(resource)
            if resource.mode() == TfMode::DataSource
                && resource.address() == "data.aws_s3_bucket.b[\"lookup\"]"
                && resource.provider() == "hashicorp/aws"
                && resource.id().map(String::as_str) == Some("b-2")
    ));
    assert_eq!(
        captured.lookup_resource("aws_s3_bucket.b"),
        TfResourceLookup::Absent
    );
    assert_eq!(
        captured.lookup_resource("data.aws_s3_bucket.b[0]"),
        TfResourceLookup::Absent
    );
    Ok(())
}

#[test]
fn captured_state_rejects_invalid_state_before_lookup_and_preserves_previous() {
    let valid = TfCapturedState::parse(ACCEPTED).expect("valid state parses");
    let invalid = br#"{"version":99,"serial":7,"lineage":"L","resources":[]}"#;
    assert!(matches!(
        valid.lookup_resource("aws_s3_bucket.b[0]"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("b-1")
    ));
    assert_eq!(
        TfCapturedState::parse(invalid),
        Err(TfStateError::UnsupportedVersion(99))
    );
    assert!(matches!(
        valid.lookup_resource("aws_s3_bucket.b[0]"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("b-1")
    ));
}

#[test]
fn public_provider_and_id_conflicts_fail_without_stale_projection() -> Result<(), String> {
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    for (resource, expected) in [
        (
            json!({
                "mode": "managed", "type": "aws_s3_bucket", "name": "bad_provider",
                "provider": 7, "instances": [{"id": "bucket-1"}],
            }),
            TfStateError::MalformedState,
        ),
        (
            json!({
                "mode": "managed", "type": "aws_s3_bucket", "name": "bad_provider",
                "provider": "provider[\"registry.terraform.io/only\"]",
                "instances": [{"id": "bucket-1"}],
            }),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({
                "mode": "managed", "type": "aws_s3_bucket", "name": "null_provider",
                "provider": null, "instances": [{"provider": "hashicorp/aws", "id": "bucket-1"}],
            }),
            TfStateError::MalformedState,
        ),
        (
            json!({
                "mode": "managed", "type": "aws_s3_bucket", "name": "conflicting_ids",
                "provider": "hashicorp/aws",
                "instances": [{"id": "direct-1", "attributes": {"id": "modern-1"}}],
            }),
            TfStateError::InvalidIdentity,
        ),
    ] {
        let bytes = encode_state(resource)?;
        assert_public_failure_recovers_projection(&bytes, expected, &accepted);
    }
    Ok(())
}

#[test]
fn public_explicit_null_id_redaction_parity_recovers_projection() -> Result<(), String> {
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    for redaction in [
        None,
        Some(json!([[]])),
        Some(json!([[{
            "type": "get_attr", "value": "id",
        }]])),
    ] {
        let mut instance = json!({"id": null});
        if let Some(sensitive_attributes) = redaction {
            instance["sensitive_attributes"] = sensitive_attributes;
        }
        let bytes = encode_state(json!({
            "mode": "managed", "type": "aws_s3_bucket", "name": "null_id",
            "provider": "hashicorp/aws", "instances": [instance],
        }))?;
        assert_public_failure_recovers_projection(&bytes, TfStateError::MalformedState, &accepted);
    }
    Ok(())
}

#[test]
fn public_modern_attributes_override_stale_legacy_ids() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_s3_bucket", "name": "mixed_attributes",
                "provider": "hashicorp/aws",
                "instances": [{
                    "attributes": {"id": "modern-1"},
                    "attributes_flat": {"id": "stale-legacy-id"},
                }],
            },
            {
                "mode": "managed", "type": "aws_s3_bucket", "name": "missing_modern_id",
                "provider": "hashicorp/aws",
                "instances": [{
                    "attributes": {"bucket": "current"},
                    "attributes_flat": {"id": "stale-legacy-id"},
                }],
            },
        ],
    }))?;
    let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
    assert!(matches!(
        &coverage,
        TerraformCoverage::Complete(captured)
            if {
                let state = captured.state();
                state.version() == 4
                    && state.serial() == 7
                    && state.lineage() == "L"
                    && state.resources().len() == 2
                    && state.resources()[0].address() == "aws_s3_bucket.mixed_attributes"
                    && state.resources()[0].provider() == "hashicorp/aws"
                    && state.resources()[0].resource_type() == "aws_s3_bucket"
                    && state.resources()[0].mode() == TfMode::Managed
                    && state.resources()[0].deposed().is_none()
                    && state.resources()[0].instance_key().is_none()
                    && state.resources()[0].id().map(String::as_str) == Some("modern-1")
                    && state.resources()[1].address() == "aws_s3_bucket.missing_modern_id"
                    && state.resources()[1].provider() == "hashicorp/aws"
                    && state.resources()[1].resource_type() == "aws_s3_bucket"
                    && state.resources()[1].mode() == TfMode::Managed
                    && state.resources()[1].deposed().is_none()
                    && state.resources()[1].instance_key().is_none()
                    && state.resources()[1].id().is_none()
            }
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.mixed_attributes"),
                    TfResourceLookup::Managed(resource)
                        if resource.id().map(String::as_str) == Some("modern-1")
                )
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.missing_modern_id"),
                    TfResourceLookup::Managed(resource) if resource.id().is_none()
                )
    ));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        coverage
    );
    Ok(())
}

#[test]
fn parse_tf_state_protects_sensitive_state_values_from_rendering() {
    let rendered = format!("{:?}", accepted_state());
    assert!(!rendered.contains("super-secret-output"));
    assert!(!rendered.contains("super-secret-attribute"));
    assert!(!rendered.contains("secret_access_key"));
    assert!(!rendered.contains("sensitive_values"));
    assert_eq!(accepted_state(), Ok(validated_state()));
}

#[test]
fn repeated_accepted_state_preserves_observable_result() {
    let first = accepted_state();
    let second = accepted_state();
    assert_eq!(first, second);
    assert_eq!(first, Ok(validated_state()));
}

#[test]
fn adverse_version_and_malformed_json_after_success_have_no_partial_state() {
    assert_eq!(accepted_state(), Ok(validated_state()));
    let unsupported = br#"{"version":99,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"b-1"}]}]}"#;
    assert_eq!(
        parse_tf_state(unsupported).map(|state| state.resources().len()),
        Err(TfStateError::UnsupportedVersion(99))
    );
    assert_eq!(
        parse_tf_state(br#"{"version":6,"serial":7,"lineage":"L","resources":[]}"#)
            .map(|state| state.resources().len()),
        Err(TfStateError::UnsupportedVersion(6))
    );
    assert_eq!(
        parse_tf_state(b"{\"version\":4,\"serial\":7,"),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(accepted_state(), Ok(validated_state()));
}

#[test]
fn consumer_rejects_bad_json_and_unsupported_version_between_distinct_states() -> Result<(), String>
{
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(captured)
            if captured.state() == &validated_state()
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.b[0]"),
                    TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("b-1")
                )
    ));

    let malformed = classify_state_source(StateFileEvidence::Readable(b"{\"version\":4,"));
    assert_eq!(
        malformed,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    let unsupported = br#"{"version":99,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"other","provider":"hashicorp/aws","instances":[{"index_key":1,"id":"b-2"}]}]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(unsupported)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(
            TfStateError::UnsupportedVersion(99)
        ))
    );

    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "other",
        "provider": "hashicorp/aws", "instances": [{"index_key": 1, "id": "b-2"}],
    }))?;
    let expected = [(
        "aws_s3_bucket.other[1]",
        "hashicorp/aws",
        "aws_s3_bucket",
        TfMode::Managed,
        Some(TfInstanceKey::Index(1)),
        Some("b-2"),
        None,
    )];
    let recovered = classify_state_source(StateFileEvidence::Readable(&bytes));
    assert!(matches!(
        &recovered,
        TerraformCoverage::Complete(captured)
            if captured.state().version() == 4
                && captured.state().serial() == 7
                && captured.state().lineage() == "L"
                && captured.state().resources().len() == 1
                && resource_identity_matches(
                    &captured.state().resources()[0],
                    expected[0].0,
                    expected[0].1,
                    expected[0].2,
                    expected[0].3,
                    expected[0].4.as_ref(),
                    expected[0].5,
                    expected[0].6,
                )
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.other[1]"),
                    TfResourceLookup::Managed(resource)
                        if resource.address() == "aws_s3_bucket.other[1]"
                            && resource.id().map(String::as_str) == Some("b-2")
                )
    ));
    Ok(())
}

#[test]
fn data_sources_without_provider_ids_remain_lookupable_but_not_importable() {
    let captured = TfCapturedState::parse(
        br#"{
            "version": 4,
            "serial": 8,
            "lineage": "L",
            "resources": [{
                "mode": "data", "type": "terraform_remote_state", "name": "peer",
                "provider": "terraform.io/builtin/terraform",
                "instances": [{"index_key": "production", "attributes": {"outputs": {"region": "west"}}}]
            }]
        }"#,
    )
    .expect("remote-state data source is retained");
    assert!(matches!(
        captured.lookup_resource("data.terraform_remote_state.peer[\"production\"]"),
        TfResourceLookup::DataSource(resource) if resource.id().is_none()
    ));
}

#[test]
fn data_source_is_retained_as_data_and_never_managed() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 0,
            "lineage": "L",
            "resources": [{
                "mode": "data",
                "type": "aws_s3_bucket",
                "name": "b",
                "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"]",
                "instances": [{"attributes": {"id": "b-1", "secret": "hidden"}}]
            }]
        }"#,
    );
    assert!(matches!(
        &parsed,
        Ok(state)
            if state.version() == 4
                && state.serial() == 0
                && state.lineage() == "L"
                && state.resources().len() == 1
                && state.resources()[0].address() == "data.aws_s3_bucket.b"
                && state.resources()[0].provider() == "registry.opentofu.org/hashicorp/aws"
                && state.resources()[0].resource_type() == "aws_s3_bucket"
                && state.resources()[0].mode() == TfMode::DataSource
                && state.resources()[0].deposed().is_none()
                && state.resources()[0].instance_key().is_none()
                && state.resources()[0].id().map(String::as_str) == Some("b-1")
    ));
    assert!(!format!("{parsed:?}").contains("hidden"));
}
