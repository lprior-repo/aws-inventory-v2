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
use inventory_assessment::iac::terraform_state::{
    TfCapturedState, TfInstanceKey, TfMode, TfState, TfStateError, parse_tf_state,
};
use serde_json::{Value, json};

fn state_with_outputs(outputs: Value) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": 0,
        "lineage": "output-validation-lineage",
        "outputs": outputs,
        "resources": []
    })
    .to_string()
    .into_bytes()
}

fn is_complete(outputs: Value) -> bool {
    let bytes = state_with_outputs(outputs);
    matches!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Complete(_)
    )
}

fn assert_malformed_outputs(outputs: Value) {
    let bytes = state_with_outputs(outputs);
    assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

fn is_invalid_state(bytes: &[u8]) -> bool {
    matches!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(_))
    )
}

fn assert_malformed_state(bytes: &[u8]) {
    assert_eq!(parse_tf_state(bytes), Err(TfStateError::MalformedState));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

fn state_with_resource(resource: Value) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": 0,
        "lineage": "output-validation-lineage",
        "resources": [resource]
    })
    .to_string()
    .into_bytes()
}
fn state_with_output_resources(
    serial: u64,
    lineage: &str,
    outputs: Value,
    resources: [(&str, &str); 2],
) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": serial,
        "lineage": lineage,
        "outputs": outputs,
        "resources": resources.into_iter().map(|(name, id)| json!({
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": name,
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [{
                "schema_version": 0,
                "index_key": 0,
                "attributes": {"id": id}
            }]
        })).collect::<Vec<_>>()
    })
    .to_string()
    .into_bytes()
}

fn assert_published_state(
    capture: &TfCapturedState,
    serial: u64,
    lineage: &str,
    resources: &[(&str, &str)],
) {
    assert_state_metadata(capture.state(), serial, lineage, resources);
}

fn assert_state_metadata(state: &TfState, serial: u64, lineage: &str, resources: &[(&str, &str)]) {
    assert_eq!(state.version(), 4);
    assert_eq!(state.serial(), serial);
    assert_eq!(state.lineage(), lineage);
    assert_eq!(state.resources().len(), resources.len());
    for (resource, (name, id)) in state.resources().iter().zip(resources) {
        assert_eq!(resource.address(), &format!("aws_s3_bucket.{name}[0]"));
        assert_eq!(resource.provider(), "registry.terraform.io/hashicorp/aws");
        assert_eq!(resource.resource_type(), "aws_s3_bucket");
        assert_eq!(resource.mode(), TfMode::Managed);
        assert!(matches!(
            resource.instance_key(),
            Some(TfInstanceKey::Index(0))
        ));
        assert_eq!(resource.id().map(String::as_str), Some(*id));
        assert!(resource.deposed().is_none());
    }
}

fn assert_managed_lookup(capture: &TfCapturedState, address: &str, id: &str) {
    assert!(matches!(
        capture.lookup_resource(address),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.address() == address && resource.id().map(String::as_str) == Some(id)
    ));
}

fn assert_absent_lookup(capture: &TfCapturedState, address: &str) {
    assert!(matches!(
        capture.lookup_resource(address),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Absent
    ));
}

#[test]
fn terraform_output_primitives_and_omitted_sensitive_are_valid() {
    assert!(is_complete(json!({
        "bucket": {"value": "assets", "type": "string"},
        "count": {"value": 3, "type": "number", "sensitive": false},
        "quoted": {"value": "1e400", "type": "number"},
        "converted": {"value": ["assets", 1, true], "type": ["list", "string"]},
        "converted_object": {"value": {"x": true}, "type": ["object", {"x": "string"}]},
        "dynamic_number": {"value": {"type": "string", "value": 3}, "type": "dynamic"},
        "enabled": {"value": true, "type": "bool", "sensitive": true},
        "empty": {"value": null, "type": "string"},
        "deprecated": {
            "value": "assets",
            "type": "string",
            "deprecated": "Use bucket_id instead"
        }
    })));
}

#[test]
fn large_cty_numbers_leave_provider_keys_and_resource_identity_intact() -> Result<(), &'static str>
{
    let valid = br#"{"version":4,"serial":1,"lineage":"L","outputs":{"large":{"type":"number","value":1e400}},"resources":[{"mode":"managed","name":"bucket","type":"aws_item","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].provider[\"west\"]","attributes":{"amount":-1.25e500}}]}]}"#;
    let TerraformCoverage::Complete(capture) =
        classify_state_source(StateFileEvidence::Readable(valid))
    else {
        return Err("large CTY values must not invalidate resource evidence");
    };
    let [item] = capture.state().resources() else {
        return Err("expected exactly one managed resource");
    };
    assert_eq!(item.address(), r#"aws_item.bucket["west"]"#);
    assert_eq!(
        item.provider(),
        r#"registry.opentofu.org/hashicorp/aws.provider["west"]"#
    );
    assert_eq!(item.id(), None);
    for bad in [
        br#"{"version":4,"serial":1e400,"lineage":"L","resources":[]}"#.as_slice(),
        br#"{"version":4,"serial":1,"lineage":"L","outputs":{"large":{"type":"number","value":1e+}},"resources":[]}"#,
        br#"{"version":4,"serial":1,"lineage":"L","outputs":{"large":{"type":"number","value":"1e+"}},"resources":[]}"#,
        br#"{"version":4,"serial":1,"lineage":"L","resources":[]}{}"#,
    ] {
        assert!(is_invalid_state(bad));
    }
    Ok(())
}

#[test]
fn optional_object_outputs_accept_present_or_omitted_attributes_and_reject_unrepresentable_numbers()
{
    let accepted = json!({
        "version": 4,
        "serial": 17,
        "lineage": "optional-output-lineage",
        "outputs": {
            "present": {
                "value": {"x": "assets"},
                "type": ["object", {"x": "string"}, ["x"]]
            },
            "omitted": {
                "value": {},
                "type": ["object", {"x": "string"}, ["x"]]
            },
            "sparse": {
                "value": {},
                "type": ["object", {"x": "string"}]
            }
        },
        "resources": [{
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "assets",
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [{
                "schema_version": 0,
                "index_key": 0,
                "attributes": {"id": "optional-output-bucket"}
            }]
        }]
    })
    .to_string()
    .into_bytes();
    let direct = parse_tf_state(&accepted).expect("direct parser accepts omitted cty attributes");
    assert_state_metadata(
        &direct,
        17,
        "optional-output-lineage",
        &[("assets", "optional-output-bucket")],
    );
    let TerraformCoverage::Complete(capture) =
        classify_state_source(StateFileEvidence::Readable(&accepted))
    else {
        panic!("valid optional-output state must be complete");
    };
    assert_published_state(
        &capture,
        17,
        "optional-output-lineage",
        &[("assets", "optional-output-bucket")],
    );
    assert_managed_lookup(
        &capture,
        "aws_s3_bucket.assets[0]",
        "optional-output-bucket",
    );
    assert_absent_lookup(&capture, "aws_s3_bucket.missing[0]");

    for outputs in [
        json!({
            "invalid_optional_name": {
                "value": {},
                "type": ["object", {"x": "string"}, ["missing"]]
            }
        }),
        json!({
            "non_string_optional_name": {
                "value": {},
                "type": ["object", {"x": "string"}, [true]]
            }
        }),
        json!({
            "wrong_type_for_sparse_attribute": {
                "value": {"x": []},
                "type": ["object", {"x": "string"}]
            }
        }),
        json!({
            "unknown_sparse_attribute": {
                "value": {"x": "assets", "unexpected": false},
                "type": ["object", {"x": "string"}]
            }
        }),
    ] {
        assert_malformed_outputs(outputs);
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&accepted)),
            TerraformCoverage::Complete(capture.clone())
        );
    }

    let unrepresentable_number = br#"{"version":4,"serial":0,"lineage":"output-validation-lineage","outputs":{"large":{"value":1e999999999999999999999,"type":"number"}},"resources":[]}"#;
    assert_malformed_state(unrepresentable_number);
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&accepted)),
        TerraformCoverage::Complete(capture)
    );
}

#[test]
fn output_validation_replay_publishes_each_exact_nonempty_state() {
    let first_bytes = state_with_output_resources(
        11,
        "output-lineage-a",
        json!({"deployment": {"value": true, "type": "string"}}),
        [("alpha", "bucket-alpha"), ("beta", "bucket-beta")],
    );
    let TerraformCoverage::Complete(first) =
        classify_state_source(StateFileEvidence::Readable(&first_bytes))
    else {
        panic!("the first valid state must be complete");
    };
    assert_published_state(
        &first,
        11,
        "output-lineage-a",
        &[("alpha", "bucket-alpha"), ("beta", "bucket-beta")],
    );
    assert_managed_lookup(&first, "aws_s3_bucket.alpha[0]", "bucket-alpha");
    assert_managed_lookup(&first, "aws_s3_bucket.beta[0]", "bucket-beta");

    let invalid_bytes = state_with_outputs(json!({
        "deployment": {"value": {"nested": true}, "type": "string"}
    }));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    let second_bytes = state_with_output_resources(
        29,
        "output-lineage-b",
        json!({
            "deployment": {
                "value": {},
                "type": ["object", {"x": "string"}]
            }
        }),
        [("gamma", "bucket-gamma"), ("delta", "bucket-delta")],
    );
    let TerraformCoverage::Complete(second) =
        classify_state_source(StateFileEvidence::Readable(&second_bytes))
    else {
        panic!("the distinct valid state after rejection must be complete");
    };
    assert_published_state(
        &second,
        29,
        "output-lineage-b",
        &[("gamma", "bucket-gamma"), ("delta", "bucket-delta")],
    );
    assert_managed_lookup(&second, "aws_s3_bucket.gamma[0]", "bucket-gamma");
    assert_managed_lookup(&second, "aws_s3_bucket.delta[0]", "bucket-delta");
    assert_absent_lookup(&second, "aws_s3_bucket.alpha[0]");
}

#[test]
fn file_state_loading_replays_rejects_and_recovers_without_stale_lookup()
-> Result<(), Box<dyn std::error::Error>> {
    let valid_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/aii06_outputs/valid-state.json"
    ))?;
    let first = TfCapturedState::parse(&valid_bytes).expect("first state fixture loads");
    assert_published_state(
        &first,
        61,
        "state-load-lineage-a",
        &[("alpha", "bucket-alpha"), ("beta", "bucket-beta")],
    );
    assert_managed_lookup(&first, "aws_s3_bucket.alpha[0]", "bucket-alpha");
    assert_managed_lookup(&first, "aws_s3_bucket.beta[0]", "bucket-beta");
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&valid_bytes)),
        TerraformCoverage::Complete(first.clone())
    );
    assert_eq!(TfCapturedState::parse(&valid_bytes), Ok(first.clone()));

    let invalid_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/aii06_outputs/invalid-state.json"
    ))?;
    assert_eq!(
        TfCapturedState::parse(&invalid_bytes),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&invalid_bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
    assert_eq!(
        TfCapturedState::parse(&invalid_bytes),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Unreadable),
        TerraformCoverage::Failed(CoverageFailure::ReadFailed)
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
        classify_state_source(StateFileEvidence::Readable(&valid_bytes)),
        TerraformCoverage::Complete(first.clone())
    );
    assert_eq!(TfCapturedState::parse(&valid_bytes), Ok(first.clone()));
    assert_managed_lookup(&first, "aws_s3_bucket.alpha[0]", "bucket-alpha");
    assert_managed_lookup(&first, "aws_s3_bucket.beta[0]", "bucket-beta");

    let recovery_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/aii06_outputs/recovery-state.json"
    ))?;
    let recovered = TfCapturedState::parse(&recovery_bytes).expect("recovery state loads");
    assert_published_state(
        &recovered,
        73,
        "state-load-lineage-b",
        &[("gamma", "bucket-gamma"), ("delta", "bucket-delta")],
    );
    assert_managed_lookup(&recovered, "aws_s3_bucket.gamma[0]", "bucket-gamma");
    assert_managed_lookup(&recovered, "aws_s3_bucket.delta[0]", "bucket-delta");
    assert_absent_lookup(&recovered, "aws_s3_bucket.alpha[0]");
    assert_absent_lookup(&recovered, "aws_s3_bucket.beta[0]");
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&recovery_bytes)),
        TerraformCoverage::Complete(recovered)
    );
    Ok(())
}

#[test]
fn sensitive_malformed_id_fails_before_redaction_and_recovers() {
    let first_bytes = state_with_output_resources(
        41,
        "sensitive-id-lineage-a",
        json!({"deployment": {"value": "sensitive-id-payload-a", "type": "string"}}),
        [("alpha", "bucket-alpha"), ("beta", "bucket-beta")],
    );
    let TerraformCoverage::Complete(first) =
        classify_state_source(StateFileEvidence::Readable(&first_bytes))
    else {
        panic!("the first valid state must be complete");
    };
    assert_published_state(
        &first,
        41,
        "sensitive-id-lineage-a",
        &[("alpha", "bucket-alpha"), ("beta", "bucket-beta")],
    );
    assert_managed_lookup(&first, "aws_s3_bucket.alpha[0]", "bucket-alpha");
    assert_managed_lookup(&first, "aws_s3_bucket.beta[0]", "bucket-beta");

    let mut malformed: Value = serde_json::from_slice(&first_bytes).expect("fixture is valid JSON");
    malformed["resources"][0]["instances"][0]["id"] = json!(42);
    malformed["resources"][0]["instances"][0]["sensitive_attributes"] =
        json!([[{"type": "get_attr", "value": "id"}]]);
    let malformed_bytes = malformed.to_string().into_bytes();
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&malformed_bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    let second_bytes = state_with_output_resources(
        53,
        "sensitive-id-lineage-b",
        json!({"deployment": {"value": "sensitive-id-payload-b", "type": "string"}}),
        [("gamma", "bucket-gamma"), ("delta", "bucket-delta")],
    );
    let TerraformCoverage::Complete(second) =
        classify_state_source(StateFileEvidence::Readable(&second_bytes))
    else {
        panic!("the distinct valid state after rejection must be complete");
    };
    assert_published_state(
        &second,
        53,
        "sensitive-id-lineage-b",
        &[("gamma", "bucket-gamma"), ("delta", "bucket-delta")],
    );
    assert_managed_lookup(&second, "aws_s3_bucket.gamma[0]", "bucket-gamma");
    assert_managed_lookup(&second, "aws_s3_bucket.delta[0]", "bucket-delta");
}

#[test]
fn large_optional_object_descriptor_is_accepted_with_omitted_values() {
    let mut attributes = serde_json::Map::new();
    let mut optional = Vec::with_capacity(4_000);
    for index in 0..4_000 {
        let name = format!("attribute_{index:04}");
        attributes.insert(name.clone(), json!("string"));
        optional.push(json!(name));
    }
    let outputs = json!({
        "large": {
            "value": vec![json!({}); 4_000],
            "type": [
                "list",
                ["object", Value::Object(attributes), optional]
            ]
        }
    });
    assert!(is_complete(outputs));
}

#[test]
fn terraform_output_nested_cty_values_are_valid() {
    assert!(is_complete(json!({
        "names": {
            "value": ["alpha", "beta"],
            "type": ["list", "string"]
        },
        "unique_names": {
            "value": ["alpha", "beta"],
            "type": ["set", "string"]
        },
        "labels": {
            "value": {"environment": "test", "region": "west"},
            "type": ["map", "string"]
        },
        "record": {
            "value": {"name": "assets", "count": 2},
            "type": ["object", {"name": "string", "count": "number"}]
        },
        "record_with_omitted_attribute": {
            "value": {"name": "assets"},
            "type": ["object", {"name": "string", "count": "number"}, ["count"]]
        },
        "coordinates": {
            "value": ["west", 4],
            "type": ["tuple", ["string", "number"]]
        },
        "nested": {
            "value": [[true, false]],
            "type": ["list", ["list", "bool"]]
        },
        "nullable": {
            "value": ["present", null],
            "type": ["list", "string"]
        },
        "dynamic": {
            "value": {
                "type": ["object", {"items": ["list", "number"]}],
                "value": {"items": [1, 2]}
            },
            "type": "dynamic"
        },
        "dynamic_null": {"value": null, "type": "dynamic"}
    })));
}

#[test]
fn malformed_output_descriptors_and_value_mismatches_fail_after_valid_state() {
    let accepted = state_with_outputs(json!({
        "bucket": {"value": "assets", "type": "string"}
    }));
    let direct = parse_tf_state(&accepted).expect("valid output parses directly");
    assert_state_metadata(&direct, 0, "output-validation-lineage", &[]);
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&accepted)),
        TerraformCoverage::Complete(_)
    ));

    for outputs in [
        json!({
            "bucket": {"value": "assets", "type": "number"}
        }),
        json!({
            "bucket": {"value": "assets", "type": true}
        }),
        json!({
            "bucket": {"value": "assets", "type": ["list"]}
        }),
        json!({
            "bucket": {"value": null, "type": ["list", true]}
        }),
        json!({
            "bucket": {
                "value": ["assets"],
                "type": ["tuple", ["string", "number"]]
            }
        }),
        json!({
            "bucket": {
                "value": ["assets", {}],
                "type": ["list", "string"]
            }
        }),
        json!({
            "bucket": {
                "value": {"name": "assets", "zone": "west"},
                "type": ["object", {"name": "string", "region": "string"}]
            }
        }),
        json!({
            "bucket": {
                "value": {"name": "assets", "region": []},
                "type": ["object", {"name": "string", "region": "string"}]
            }
        }),
        json!({
            "bucket": {
                "value": {"nested": true},
                "type": "string"
            }
        }),
        json!({
            "bucket": {
                "value": [],
                "type": "string"
            }
        }),
        json!({
            "bucket": {
                "value": "assets",
                "type": "string",
                "sensitive": "false"
            }
        }),
        json!({
            "bucket": {"value": "assets", "type": "string", "unknown": false}
        }),
        json!({
            "bucket": {
                "value": {"arbitrary": [1, true, null]},
                "type": "dynamic"
            }
        }),
        json!({
            "bucket": {
                "value": {"type": "string"},
                "type": "dynamic"
            }
        }),
        json!({
            "bucket": {
                "value": {"type": ["list"], "value": []},
                "type": "dynamic"
            }
        }),
        json!({
            "bucket": {
                "value": {"value": "assets"},
                "type": "dynamic"
            }
        }),
        json!({
            "bucket": {
                "value": {"type": "string", "value": {}},
                "type": "dynamic"
            }
        }),
        json!({
            "bucket": {
                "value": "assets",
                "type": "string",
                "deprecated": false
            }
        }),
        json!({
            "bucket": {"value": null, "type": "string", "unknown": true}
        }),
        json!({
            "bucket": {"value": "assets"}
        }),
        json!({"bucket": null}),
    ] {
        assert_malformed_outputs(outputs);
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(&accepted)),
            TerraformCoverage::Complete(_)
        ));
    }
}

#[test]
fn conflicting_instance_provider_aliases_fail_while_same_alias_keys_are_valid() {
    let instance = |key: &str, alias: &str, id: &str| {
        json!({
            "schema_version": 0,
            "index_key": key,
            "provider": format!(
                "provider[\"registry.opentofu.org/hashicorp/aws\"].{alias}[\"{key}\"]"
            ),
            "id": id
        })
    };
    let state = |east_alias: &str| {
        state_with_resource(json!({
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "regional",
            "instances": [
                instance("west", "regional", "bucket-west"),
                instance("east", east_alias, "bucket-east")
            ]
        }))
    };

    let accepted = state("regional");
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&accepted)),
        TerraformCoverage::Complete(_)
    ));

    let TerraformCoverage::Complete(capture) =
        classify_state_source(StateFileEvidence::Readable(&accepted))
    else {
        panic!("same provider alias keys must be accepted");
    };
    let resources = capture.state().resources();
    assert_eq!(resources.len(), 2);
    assert_eq!(resources[0].address(), "aws_s3_bucket.regional[\"west\"]");
    assert_eq!(
        resources[0].provider(),
        r#"registry.opentofu.org/hashicorp/aws.regional["west"]"#
    );
    assert_eq!(resources[0].id().map(String::as_str), Some("bucket-west"));
    assert_eq!(resources[1].address(), "aws_s3_bucket.regional[\"east\"]");
    assert_eq!(
        resources[1].provider(),
        r#"registry.opentofu.org/hashicorp/aws.regional["east"]"#
    );
    assert_eq!(resources[1].id().map(String::as_str), Some("bucket-east"));
    assert!(matches!(
        capture.lookup_resource("aws_s3_bucket.regional[\"west\"]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("bucket-west")
                && resource.provider() == r#"registry.opentofu.org/hashicorp/aws.regional["west"]"#
    ));

    let conflicting = state("other");
    assert!(is_invalid_state(&conflicting));
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&accepted)),
        TerraformCoverage::Complete(_)
    ));
}

#[test]
fn invalid_instance_status_and_schema_version_fail_after_valid_state() {
    let state = |status: Option<&str>, schema_version: Value| {
        let mut instance = json!({
            "schema_version": schema_version,
            "index_key": 0,
            "id": "bucket-1"
        });
        if let Some(present_status) = status {
            instance["status"] = json!(present_status);
        }
        state_with_resource(json!({
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "assets",
            "provider": "registry.terraform.io/hashicorp/aws",
            "instances": [instance]
        }))
    };

    let accepted = state(None, json!(0));
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&accepted)),
        TerraformCoverage::Complete(_)
    ));
    let tainted = state(Some("tainted"), json!(0));
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&tainted)),
        TerraformCoverage::Complete(_)
    ));

    for invalid in [
        state(Some("unknown"), json!(0)),
        state(None, json!("0")),
        state(None, json!(-1)),
    ] {
        assert!(is_invalid_state(&invalid));
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(&accepted)),
            TerraformCoverage::Complete(_)
        ));
    }
}
