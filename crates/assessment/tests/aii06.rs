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
    CoverageFailure, MAX_STATE_BYTES, MAX_STATE_DEPTH, MAX_STATE_INSTANCES, MAX_STATE_JSON_VALUES,
    StateFileEvidence, TerraformCoverage, UnobservedReason, classify_state_source,
};
use inventory_assessment::iac::terraform_state::{
    TfCapturedState, TfInstanceKey, TfMode, TfResource, TfStateError,
};
use proptest::prelude::*;
use serde_json::{Value, json};

#[path = "aii06/consumer_context.rs"]
mod consumer_context;
#[path = "aii06/coverage_metadata.rs"]
mod coverage_metadata;
#[path = "aii06/resource_identity.rs"]
mod resource_identity;
#[path = "../test_support/aii06_temp_state_dir.rs"]
mod temp_state_dir;
#[path = "aii06/wire_v4.rs"]
mod wire_v4;

fn json_value_count(value: &Value) -> usize {
    match value {
        Value::Array(values) => 1 + values.iter().map(json_value_count).sum::<usize>(),
        Value::Object(fields) => 1 + fields.values().map(json_value_count).sum::<usize>(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 1,
    }
}

fn resource(name: &str, id: &str) -> serde_json::Value {
    json!({
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": name,
        "provider": "registry.terraform.io/hashicorp/aws",
        "instances": [{
            "schema_version": 0,
            "index_key": 0,
            "attributes": {"id": id}
        }]
    })
}

fn state_with_resources(count: usize) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": 1,
        "lineage": "lineage-resource-count",
        "resources": (0..count)
            .map(|index| resource(&format!("r{index}"), &format!("bucket-{index}")))
            .collect::<Vec<_>>()
    })
    .to_string()
    .into_bytes()
}

fn state_with_value_count(target: usize) -> Vec<u8> {
    let mut state = json!({
        "version": 4,
        "serial": 0,
        "lineage": "lineage-value-count",
        "resources": [
            {
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "padding_first",
                "provider": "registry.terraform.io/hashicorp/aws",
                "instances": [{
                    "schema_version": 0,
                    "index_key": 0,
                    "attributes": {"id": "padding-first-id", "padding": []}
                }]
            },
            {
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "padding_second",
                "provider": "registry.terraform.io/hashicorp/aws",
                "instances": [{
                    "schema_version": 0,
                    "index_key": 0,
                    "attributes": {"id": "padding-second-id", "padding": []}
                }]
            }
        ]
    });
    let padding_len = target - json_value_count(&state);
    let first_padding_len = padding_len / 2;
    state["resources"][0]["instances"][0]["attributes"]["padding"] =
        json!(vec!["x"; first_padding_len]);
    state["resources"][1]["instances"][0]["attributes"]["padding"] =
        json!(vec!["x"; padding_len - first_padding_len]);
    state.to_string().into_bytes()
}

fn valid_state(serial: u64, lineage: &str, id: &str) -> Vec<u8> {
    json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": serial,
        "lineage": lineage,
        "outputs": {},
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "assets",
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [{
                "schema_version": 0,
                "index_key": 0,
                "attributes": {"id": id}
            }]
        }]
    })
    .to_string()
    .into_bytes()
}

fn state_with_terraform_version(
    serial: u64,
    lineage: &str,
    id: &str,
    terraform_version: &str,
) -> Vec<u8> {
    let mut state: Value = serde_json::from_slice(&valid_state(serial, lineage, id))
        .expect("fixture must be valid JSON");
    state["terraform_version"] = json!(terraform_version);
    state.to_string().into_bytes()
}

fn assert_resource_identity(
    resource: &TfResource,
    address: &str,
    provider: &str,
    resource_type: &str,
    mode: TfMode,
    instance_key: Option<&TfInstanceKey>,
    id: Option<&str>,
    deposed: Option<&str>,
) {
    assert_eq!(resource.address(), address);
    assert_eq!(resource.provider(), provider);
    assert_eq!(resource.resource_type(), resource_type);
    assert_eq!(resource.mode(), mode);
    assert_eq!(resource.instance_key(), instance_key);
    assert_eq!(resource.id().map(String::as_str), id);
    assert_eq!(resource.deposed().map(|key| key.as_str()), deposed);
}

fn assert_exact_single_resource_state(
    coverage: &TerraformCoverage,
    serial: u64,
    lineage: &str,
    name: &str,
    id: &str,
) {
    let TerraformCoverage::Complete(state) = coverage else {
        panic!("expected complete Terraform state");
    };
    assert_eq!(state.state().version(), 4);
    assert_eq!(state.state().serial(), serial);
    assert_eq!(state.state().lineage(), lineage);
    let [resource] = state.state().resources() else {
        panic!("expected one resource identity");
    };
    assert_resource_identity(
        resource,
        &format!("aws_s3_bucket.{name}[0]"),
        "registry.terraform.io/hashicorp/aws",
        "aws_s3_bucket",
        TfMode::Managed,
        Some(&TfInstanceKey::Index(0)),
        Some(id),
        None,
    );
}

#[test]
fn terraform_version_signed_component_bounds_preserve_prerelease_and_recover() {
    for (serial, accepted_version, overflowing_version) in [
        (
            80,
            "9223372036854775807.0.0-rc.1",
            "9223372036854775808.0.0-rc.1",
        ),
        (
            81,
            "0.9223372036854775807.0-rc.1",
            "0.9223372036854775808.0-rc.1",
        ),
        (
            82,
            "0.0.9223372036854775807-rc.1",
            "0.0.9223372036854775808-rc.1",
        ),
    ] {
        let lineage = format!("lineage-version-bound-{serial}");
        let id = format!("version-bound-bucket-{serial}");
        let accepted_bytes = state_with_terraform_version(serial, &lineage, &id, accepted_version);
        let accepted = classify_state_source(StateFileEvidence::Readable(&accepted_bytes));
        assert_exact_single_resource_state(&accepted, serial, &lineage, "assets", &id);

        let overflowing_bytes =
            state_with_terraform_version(serial, &lineage, &id, overflowing_version);
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&overflowing_bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );

        let recovered_serial = serial + 100;
        let recovered_lineage = format!("lineage-version-recovery-{recovered_serial}");
        let recovered_id = format!("version-recovery-bucket-{recovered_serial}");
        let recovered_bytes = state_with_terraform_version(
            recovered_serial,
            &recovered_lineage,
            &recovered_id,
            "1.2.3-beta.2",
        );
        let recovered = classify_state_source(StateFileEvidence::Readable(&recovered_bytes));
        assert_exact_single_resource_state(
            &recovered,
            recovered_serial,
            &recovered_lineage,
            "assets",
            &recovered_id,
        );
    }

    for (serial, invalid_version) in [
        (83, "-1.2.3"),
        (84, "1.-2.3"),
        (85, "1.2.-3"),
        (86, "+1.2.3"),
        (87, "1.+2.3"),
        (88, "1.2.+3"),
        (89, ".1.2"),
        (90, "1..2"),
        (91, "1.2."),
    ] {
        let lineage = format!("lineage-version-sign-{serial}");
        let id = format!("version-sign-bucket-{serial}");
        let accepted_bytes =
            state_with_terraform_version(serial, &lineage, &id, "1.2.3-beta.2+build.7");
        let accepted = classify_state_source(StateFileEvidence::Readable(&accepted_bytes));
        assert_exact_single_resource_state(&accepted, serial, &lineage, "assets", &id);

        let invalid_bytes = state_with_terraform_version(serial, &lineage, &id, invalid_version);
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState)),
            "signed version component {invalid_version:?} must be rejected"
        );

        let recovered_serial = serial + 100;
        let recovered_lineage = format!("lineage-version-sign-recovery-{recovered_serial}");
        let recovered_id = format!("version-sign-recovery-bucket-{recovered_serial}");
        let recovered_bytes = state_with_terraform_version(
            recovered_serial,
            &recovered_lineage,
            &recovered_id,
            "1.2.3-beta.2+build.7",
        );
        let recovered = classify_state_source(StateFileEvidence::Readable(&recovered_bytes));
        assert_exact_single_resource_state(
            &recovered,
            recovered_serial,
            &recovered_lineage,
            "assets",
            &recovered_id,
        );
    }
}

#[test]
fn readable_state_is_complete_for_its_exact_artifact_and_repeatable() {
    let bytes = valid_state(42, "lineage-assessment-01", "assessment-assets");
    let expected = TfCapturedState::parse(&bytes).expect("fixture must be valid");
    let first = classify_state_source(StateFileEvidence::Readable(&bytes));
    assert_eq!(first, TerraformCoverage::Complete(expected));
    assert_exact_single_resource_state(
        &first,
        42,
        "lineage-assessment-01",
        "assets",
        "assessment-assets",
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        first
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Absent),
        TerraformCoverage::Unobserved(UnobservedReason::FileAbsent)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(b"")),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

#[test]
fn empty_root_module_field_matches_an_absent_module_field() {
    let absent = json!({
        "version": 4,
        "serial": 12,
        "lineage": "root-module-parity",
        "resources": [resource("assets", "root-module-id")]
    });
    let mut explicitly_empty = absent.clone();
    explicitly_empty["resources"][0]["module"] = json!("");
    let absent_bytes = absent.to_string().into_bytes();
    let empty_bytes = explicitly_empty.to_string().into_bytes();

    assert_eq!(
        TfCapturedState::parse(&empty_bytes),
        TfCapturedState::parse(&absent_bytes)
    );
    let absent_coverage = classify_state_source(StateFileEvidence::Readable(&absent_bytes));
    let empty_coverage = classify_state_source(StateFileEvidence::Readable(&empty_bytes));
    assert_eq!(empty_coverage, absent_coverage);
    assert_exact_single_resource_state(
        &empty_coverage,
        12,
        "root-module-parity",
        "assets",
        "root-module-id",
    );
}

#[test]
fn supplied_valid_empty_state_is_complete_and_distinct_from_no_evidence() {
    let bytes = br#"{"version":4,"serial":0,"lineage":"empty-state-lineage","resources":[]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        TerraformCoverage::Complete(TfCapturedState::parse(bytes).expect("fixture must be valid"))
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::NotSupplied),
        TerraformCoverage::Unobserved(UnobservedReason::NotSupplied)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Absent),
        TerraformCoverage::Unobserved(UnobservedReason::FileAbsent)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(b"")),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

#[test]
fn unreadable_state_fails_even_after_a_valid_result() {
    let bytes = valid_state(1, "lineage-one", "bucket-one");
    let accepted = classify_state_source(StateFileEvidence::Readable(&bytes));
    assert!(matches!(&accepted, TerraformCoverage::Complete(_)));
    assert_eq!(
        classify_state_source(StateFileEvidence::Unreadable),
        TerraformCoverage::Failed(CoverageFailure::ReadFailed)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        accepted
    );
}

#[test]
fn malformed_known_instance_fields_fail_and_recover_without_stale_coverage() {
    let valid = valid_state(31, "lineage-instance-fields", "valid-before-rejection");
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid));
    assert_exact_single_resource_state(
        &accepted,
        31,
        "lineage-instance-fields",
        "assets",
        "valid-before-rejection",
    );

    let mut invalid_dependencies: Value =
        serde_json::from_slice(&valid).expect("fixture must be valid JSON");
    invalid_dependencies["resources"][0]["instances"][0]["dependencies"] = json!(42);
    let mut invalid_flat_attributes: Value =
        serde_json::from_slice(&valid).expect("fixture must be valid JSON");
    invalid_flat_attributes["resources"][0]["instances"][0]["attributes_flat"] = json!({"id": 42});

    for (invalid, recovery_serial, recovery_lineage, recovery_id) in [
        (
            invalid_dependencies,
            32,
            "lineage-dependencies-recovery",
            "dependencies-recovered-id",
        ),
        (
            invalid_flat_attributes,
            33,
            "lineage-flat-attributes-recovery",
            "flat-attributes-recovered-id",
        ),
    ] {
        let invalid_bytes = invalid.to_string().into_bytes();
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        let recovered = valid_state(recovery_serial, recovery_lineage, recovery_id);
        assert_exact_single_resource_state(
            &classify_state_source(StateFileEvidence::Readable(&recovered)),
            recovery_serial,
            recovery_lineage,
            "assets",
            recovery_id,
        );
    }
}

fn state_with_sensitive_numeric_index(
    typed: bool,
    numeric_string: bool,
    token: &str,
    serial: u64,
    lineage: &str,
    secret_id: &str,
) -> Vec<u8> {
    let valid = valid_state(serial, lineage, secret_id);
    let mut state: Value = serde_json::from_slice(&valid).expect("fixture must be valid JSON");
    let number_value = if typed {
        "AI06_TYPED_NUMERIC_VALUE"
    } else {
        "AI06_BARE_SENSITIVITY_NUMBER"
    };
    state["resources"][0]["instances"][0]["sensitive_attributes"] = if typed {
        json!([[
            {"type": "get_attr", "value": "id"},
            {
                "type": "index",
                "value": {"type": "number", "value": number_value}
            }
        ]])
    } else {
        json!([[
            {"type": "get_attr", "value": "id"},
            {"type": "index", "value": number_value}
        ]])
    };
    let owned_state = state.to_string();
    let inner_state = if typed && numeric_string {
        owned_state.replace("AI06_TYPED_NUMERIC_VALUE", token)
    } else if typed {
        owned_state.replace(r#""AI06_TYPED_NUMERIC_VALUE""#, token)
    } else {
        owned_state.replace(r#""AI06_BARE_SENSITIVITY_NUMBER""#, token)
    };
    inner_state.into_bytes()
}

#[test]
fn sensitive_numeric_indices_cover_cty_bounds_without_leaks_or_stale_adoption() {
    for typed in [false, true] {
        let accepted_tokens = if typed {
            [
                ("0e1000000000", false, 62),
                ("8e646456992", false, 63),
                ("1", true, 64),
            ]
        } else {
            [
                ("0e1000000000", false, 65),
                ("8e646456992", false, 66),
                ("1", false, 67),
            ]
        };
        for (token, numeric_string, serial) in accepted_tokens {
            let secret_id = format!("AI06_SECRET_ACCEPTED_INDEX_{serial}");
            let lineage = format!("lineage-sensitive-index-accepted-{serial}");
            let bytes = state_with_sensitive_numeric_index(
                typed,
                numeric_string,
                token,
                serial,
                &lineage,
                &secret_id,
            );
            let accepted = classify_state_source(StateFileEvidence::Readable(&bytes));
            assert!(matches!(
                &accepted,
                TerraformCoverage::Complete(state)
                    if state.state().serial() == serial
                        && state.state().lineage().as_str() == lineage
                        && state.state().resources().len() == 1
                        && state.state().resources()[0].id().is_none()
            ));
            assert!(!format!("{accepted:?}").contains(&secret_id));
            if numeric_string {
                assert!(std::str::from_utf8(&bytes).is_ok_and(|state| {
                    state.contains(&format!(r#""type":"number","value":"{token}""#))
                }));
            }
        }

        let serial = if typed { 69 } else { 68 };
        let token = "9e646456992";
        let secret_id = format!("AI06_SECRET_REJECTED_INDEX_{serial}");
        let lineage = format!("lineage-sensitive-index-rejected-{serial}");
        let malformed =
            state_with_sensitive_numeric_index(typed, false, token, serial, &lineage, &secret_id);
        assert!(std::str::from_utf8(&malformed).is_ok_and(|state| {
            let raw_numeric = format!(r#""value":{token}"#);
            let typed_number = format!(r#""type":"number","value":{token}"#);
            state.contains(&raw_numeric) && (!typed || state.contains(&typed_number))
        }));
        let rejected = classify_state_source(StateFileEvidence::Readable(&malformed));
        assert_eq!(
            rejected,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        assert!(!format!("{rejected:?}").contains(&secret_id));
        assert!(!format!("{rejected:?}").contains(token));

        let recovery_serial = serial + 10;
        let recovery_lineage = format!("lineage-sensitive-index-recovery-{recovery_serial}");
        let recovery_id = format!("public-id-after-index-rejection-{recovery_serial}");
        let recovered = valid_state(recovery_serial, &recovery_lineage, &recovery_id);
        assert_exact_single_resource_state(
            &classify_state_source(StateFileEvidence::Readable(&recovered)),
            recovery_serial,
            &recovery_lineage,
            "assets",
            &recovery_id,
        );
    }
}

#[test]
fn malformed_or_incomplete_state_fails_without_reusing_prior_success() {
    let valid = valid_state(7, "lineage-seven", "bucket-seven");
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid));
    assert!(matches!(&accepted, TerraformCoverage::Complete(_)));

    for (invalid, expected_error) in [
        (b"{".as_slice(), TfStateError::MalformedState),
        (
            br#"{"version":4,"lineage":"lineage","resources":[]}"#.as_slice(),
            TfStateError::MalformedState,
        ),
        (
            br#"{"version":4,"serial":null,"lineage":"lineage","resources":[]}"#.as_slice(),
            TfStateError::MalformedState,
        ),
        (
            br#"{"version":4,"serial":0,"lineage":"   ","resources":[]}"#.as_slice(),
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":5,"serial":1,"lineage":"lineage","resources":[]}"#.as_slice(),
            TfStateError::UnsupportedVersion(5),
        ),
    ] {
        assert_eq!(TfCapturedState::parse(invalid), Err(expected_error.clone()));
        let result = classify_state_source(StateFileEvidence::Readable(invalid));
        assert_eq!(
            result,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(expected_error))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(invalid)),
            result
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&valid)),
            accepted
        );
    }
}

#[test]
fn duplicate_coverage_fields_are_rejected_after_a_valid_state() {
    let valid = valid_state(9, "lineage-nine", "bucket-nine");
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid));
    assert!(matches!(&accepted, TerraformCoverage::Complete(_)));

    for ambiguous in [
        br#"{"version":4,"serial":null,"serial":0,"lineage":"L","resources":[]}"#.as_slice(),
        br#"{"version":4,"serial":0,"lineage":"L","lineage":"M","resources":[]}"#.as_slice(),
        br#"{"version":4,"serial":0,"lineage":"L","resources":[{"mode":"managed","mode":"data","type":"aws_s3_bucket","name":"assets","provider":"hashicorp/aws","instances":[] }]}"#,
    ] {
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(ambiguous)),
            TerraformCoverage::Failed(CoverageFailure::AmbiguousState)
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&valid)),
            accepted
        );
    }
}

#[test]
fn ordered_resources_are_preserved_and_later_invalid_resource_rejects_state() {
    let bytes = json!({
        "version": 4,
        "serial": 2,
        "lineage": "lineage-order",
        "resources": [resource("zeta", "bucket-z"), resource("alpha", "bucket-a")]
    })
    .to_string()
    .into_bytes();
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(&bytes))
    else {
        panic!("valid ordered state must be complete");
    };
    let resources = state.state().resources();
    assert_eq!(resources.len(), 2);
    assert_eq!(resources[0].address(), "aws_s3_bucket.zeta[0]");
    assert_eq!(resources[1].address(), "aws_s3_bucket.alpha[0]");

    let later_invalid = json!({
        "version": 4,
        "serial": 2,
        "lineage": "lineage-order",
        "resources": [resource("zeta", "bucket-z"), {
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "alpha",
            "provider": "hashicorp/aws"
        }]
    })
    .to_string()
    .into_bytes();
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&later_invalid)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

#[test]
fn instance_expansion_limit_accepts_unique_instances_and_rejects_one_more() {
    let first_count = MAX_STATE_INSTANCES / 2;
    let make_state = |second_count: usize| {
        let resources = [("first", first_count), ("second", second_count)]
            .into_iter()
            .map(|(name, count)| {
                let instances = (0..count)
                    .map(|index| {
                        json!({
                            "schema_version": 0,
                            "index_key": index,
                            "attributes": {"id": format!("bucket-{name}-{index}")}
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "mode": "managed",
                    "type": "aws_s3_bucket",
                    "name": name,
                    "provider": "hashicorp/aws",
                    "instances": instances
                })
            })
            .collect::<Vec<_>>();
        json!({
            "version": 4,
            "serial": 1,
            "lineage": "lineage-expansion",
            "resources": resources
        })
        .to_string()
        .into_bytes()
    };
    let at_limit = make_state(MAX_STATE_INSTANCES - first_count);
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(&at_limit))
    else {
        panic!("unique instances split across resources must complete at the limit");
    };
    let resources = state.state().resources();
    assert_eq!(resources.len(), MAX_STATE_INSTANCES);
    assert_eq!(resources[0].address(), "aws_s3_bucket.first[0]");
    assert_eq!(
        resources[0].id().map(String::as_str),
        Some("bucket-first-0")
    );
    assert_eq!(
        resources[first_count - 1].address(),
        &format!("aws_s3_bucket.first[{}]", first_count - 1)
    );
    assert_eq!(resources[first_count].address(), "aws_s3_bucket.second[0]");
    assert_eq!(
        resources[MAX_STATE_INSTANCES - 1].address(),
        &format!(
            "aws_s3_bucket.second[{}]",
            MAX_STATE_INSTANCES - first_count - 1
        )
    );

    let over_limit = make_state(MAX_STATE_INSTANCES - first_count + 1);
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&over_limit)),
        TerraformCoverage::Failed(CoverageFailure::StateExpansionLimit {
            max_instances: MAX_STATE_INSTANCES,
        })
    );
}

#[test]
fn state_resource_count_above_previous_cutoff_is_complete_when_within_other_budgets() {
    let bytes = state_with_resources(4_097);
    assert!(bytes.len() <= MAX_STATE_BYTES);
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Complete(ref state) if state.state().resources().len() == 4_097
    ));
}

#[test]
fn valid_nested_state_reports_depth_exhaustion_and_recovers_without_stale_capture() {
    let classify = |levels, serial| {
        let open = "[".repeat(levels);
        let close = "]".repeat(levels);
        let state = format!(
            r#"{{"version":4,"lineage":"nested","serial":{serial},"resources":[],"extra":{open}0{close}}}"#
        );
        classify_state_source(StateFileEvidence::Readable(state.as_bytes()))
    };
    assert!(matches!(
        classify(MAX_STATE_DEPTH - 1, 11),
        TerraformCoverage::Complete(state) if state.state().serial() == 11
    ));
    assert_eq!(
        classify(MAX_STATE_DEPTH, 12),
        TerraformCoverage::Failed(CoverageFailure::StateDepthLimit {
            max_depth: MAX_STATE_DEPTH,
        })
    );
    assert!(matches!(
        classify(MAX_STATE_DEPTH - 1, 13),
        TerraformCoverage::Complete(state) if state.state().serial() == 13
    ));
}

#[test]
fn state_json_value_limit_accepts_exact_limit_and_rejects_one_more() {
    let at_limit = state_with_value_count(MAX_STATE_JSON_VALUES);
    assert!(at_limit.len() <= MAX_STATE_BYTES);
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(&at_limit))
    else {
        panic!("state values split across resources must complete at the exact limit");
    };
    assert_eq!(state.state().resources().len(), 2);
    assert_eq!(
        state.state().resources()[0].address(),
        "aws_s3_bucket.padding_first[0]"
    );
    assert_eq!(
        state.state().resources()[0].id().map(String::as_str),
        Some("padding-first-id")
    );
    assert_eq!(
        state.state().resources()[1].address(),
        "aws_s3_bucket.padding_second[0]"
    );
    assert_eq!(
        state.state().resources()[1].id().map(String::as_str),
        Some("padding-second-id")
    );

    let over_limit = state_with_value_count(MAX_STATE_JSON_VALUES + 1);
    assert!(over_limit.len() <= MAX_STATE_BYTES);
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&over_limit)),
        TerraformCoverage::Failed(CoverageFailure::StateComplexityLimit {
            max_values: MAX_STATE_JSON_VALUES,
        })
    );
}

#[test]
fn zero_serial_is_present_and_valid_for_a_readable_state() {
    let bytes = valid_state(0, "lineage-zero-serial", "bucket-zero");
    let expected =
        TerraformCoverage::Complete(TfCapturedState::parse(&bytes).expect("fixture must be valid"));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        expected
    );
}

#[test]
fn state_bytes_at_the_resource_limit_are_accepted_and_one_more_byte_fails() {
    let mut exact = valid_state(3, "lineage-limit", "bucket-limit");
    assert!(exact.len() <= MAX_STATE_BYTES);
    exact.resize(MAX_STATE_BYTES, b' ');
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&exact)),
        TerraformCoverage::Complete(_)
    ));
    exact.push(b' ');
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&exact)),
        TerraformCoverage::Failed(CoverageFailure::StateTooLarge {
            max_bytes: MAX_STATE_BYTES,
        })
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x000A_1106),
        ..ProptestConfig::default()
    })]
    #[test]
    fn accepted_state_stays_exact_and_semantic_faults_never_reuse_it(
        serial in any::<u64>(),
        lineage in "[A-Za-z0-9-]{1,48}",
        id in "[A-Za-z0-9-]{1,48}",
        fault in 0u8..4,
    ) {
        let bytes = valid_state(serial, &lineage, &id);
        let accepted = classify_state_source(StateFileEvidence::Readable(&bytes));
        prop_assert!(matches!(
            &accepted,
            TerraformCoverage::Complete(state)
                if state.state().serial() == serial
                    && state.state().lineage().as_str() == lineage
                    && state.state().resources().len() == 1
                    && state.state().resources().first().is_some_and(|resource|
                        resource.address() == "aws_s3_bucket.assets[0]" && resource.id() == Some(&id)
                    )
        ), "accepted capture lost serial, lineage or instance identity");
        prop_assert_eq!(
            &classify_state_source(StateFileEvidence::Readable(&bytes)),
            &accepted
        );

        let mut semantic_fault: Value = serde_json::from_slice(&bytes).expect("fixture is JSON");
        match fault {
            0 => semantic_fault["resources"][0]["instances"][0]["skip_destroy"] = json!(42),
            1 => semantic_fault["resources"][0]["instances"][0]["status"] = json!("ready"),
            2 => semantic_fault["resources"][0]["instances"][0]["private"] = json!("!"),
            _ => semantic_fault["resources"][0]["instances"][0]["create_before_destroy"] = json!("true"),
        }
        let owned_semantic_fault = semantic_fault.to_string().into_bytes();
        prop_assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&owned_semantic_fault)),
            match fault {
                1 => TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity)),
                _ => TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState)),
            }
        );
        prop_assert_eq!(
            &classify_state_source(StateFileEvidence::Readable(&bytes)),
            &accepted
        );

        let syntax_fault = classify_state_source(StateFileEvidence::Readable(b"not a Terraform state"));
        prop_assert_eq!(
            syntax_fault,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        prop_assert_eq!(
            &classify_state_source(StateFileEvidence::Readable(&bytes)),
            &accepted
        );
    }
}
