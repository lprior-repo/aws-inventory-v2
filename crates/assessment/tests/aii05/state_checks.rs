use super::{TfStateError, parse_tf_state};
use inventory_assessment::iac::terraform_state::{
    DeposedKey, TfCapturedState, TfInstanceKey, TfMode, TfResourceLookup,
};
use serde_json::{Value, json};

fn encode_state_check_document(document: Value) -> Vec<u8> {
    serde_json::to_vec(&document).expect("state fixture serializes")
}

fn empty_state_with_resources(resources: Value) -> Value {
    json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": resources,
    })
}

#[test]
fn compound_sensitive_set_element_paths_preserve_unrelated_ids() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "nested_set",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": "public-resource-id",
                "attributes": {
                    "id": "public-resource-id",
                    "members": [{"secret": "nested-set-secret"}]
                },
                "sensitive_attributes": [
                    [
                        {"type": "get_attr", "value": "members"},
                        {
                            "type": "index",
                            "value": {
                                "type": ["object", {"secret": "string"}],
                                "value": {"secret": "nested-set-secret"}
                            }
                        },
                        {"type": "get_attr", "value": "secret"}
                    ],
                    [{"type": "get_attr", "value": "name"}]
                ]
            }]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "sensitive_id",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": "sensitive-resource-id",
                "sensitive_attributes": [[{"type": "get_attr", "value": "id"}]]
            }]
        }
    ])));

    let state = parse_tf_state(&bytes).expect("compound set-element sensitivity paths parse");
    assert_eq!(state.resources()[0].address(), "aws_item.nested_set");
    assert_eq!(
        state.resources()[0].id().map(String::as_str),
        Some("public-resource-id")
    );
    assert_eq!(state.resources()[1].id(), None);
    let rendered = format!("{state:?}");
    assert!(rendered.contains("public-resource-id"));
    assert!(!rendered.contains("nested-set-secret"));
    assert!(!rendered.contains("sensitive-resource-id"));
}

#[test]
fn malformed_compound_sensitive_path_rejection_does_not_replace_captured_state() {
    let captured = TfCapturedState::parse(
        br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"existing","provider":"hashicorp/aws","instances":[{"id":"existing-id"}]}]}"#,
    )
    .expect("prior state parses");
    let malformed = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "valid_before_error",
            "provider": "hashicorp/aws", "instances": [{"id": "partial-id"}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "malformed_path",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": "unpublished-id",
                "sensitive_attributes": [[
                    {"type": "get_attr", "value": "members"},
                    {
                        "type": "index",
                        "value": {
                            "type": ["object", {"credential": "string"}],
                            "value": {"credential": []}
                        }
                    },
                    {"type": "get_attr", "value": "credential"}
                ]]
            }]
        }
    ])));

    assert_eq!(
        TfCapturedState::parse(&malformed),
        Err(TfStateError::MalformedState)
    );
    assert!(matches!(
        captured.lookup_resource("aws_item.existing"),
        TfResourceLookup::Managed(resource)
            if resource.mode() == TfMode::Managed
                && resource.address() == "aws_item.existing"
                && resource.id().map(String::as_str) == Some("existing-id")
    ));
}

#[test]
fn nested_sensitive_set_index_accepts_writer_cty_descriptor() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([{
        "mode": "managed", "type": "aws_item", "name": "nested_set",
        "provider": "hashicorp/aws",
        "instances": [{
            "id": "public-resource-id",
            "attributes": {
                "id": "public-resource-id",
                "members": [{"secret": "nested-set-secret"}]
            },
            "sensitive_attributes": [[
                {"type": "get_attr", "value": "members"},
                {
                    "type": "index",
                    "value": {
                        "type": ["object", {"secret": "string"}],
                        "value": {"secret": "nested-set-secret"}
                    }
                },
                {"type": "get_attr", "value": "secret"}
            ]]
        }]
    }])));
    let state = parse_tf_state(&bytes).expect("writer cty index descriptor is valid");
    assert_eq!(state.resources()[0].address(), "aws_item.nested_set");
    assert_eq!(
        state.resources()[0].id().map(String::as_str),
        Some("public-resource-id")
    );
    assert!(!format!("{state:?}").contains("nested-set-secret"));
}

#[test]
fn resource_writer_check_accepts_long_escaped_control_index() {
    let key = "\0".repeat(200);
    let object_address = format!(r#"aws_item.b["{}"]"#, "\\u0000".repeat(200));
    let bytes = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "b",
            "provider": "hashicorp/aws",
            "instances": [{"index_key": key, "id": "writer-id"}]
        }],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": "aws_item.b",
            "status": "pass",
            "objects": [{"object_addr": object_address, "status": "pass"}]
        }]
    }));
    let expected_address = format!(r#"aws_item.b["{}"]"#, "\\u0000".repeat(200));
    let captured = TfCapturedState::parse(&bytes).expect("writer-shaped check address parses");
    assert!(matches!(
        captured.lookup_resource(&expected_address),
        TfResourceLookup::Managed(resource)
            if resource.address() == &expected_address
                && resource.provider() == "hashicorp/aws"
                && resource.resource_type() == "aws_item"
                && resource.mode() == TfMode::Managed
                && resource.instance_key() == Some(&TfInstanceKey::Key("\0".repeat(200)))
                && resource.id().map(String::as_str) == Some("writer-id")
    ));
}

#[test]
fn resource_writer_check_rejects_module_address_over_budget() {
    let module = format!(
        "module.{}.module.{}.module.{}.module.{}",
        "a".repeat(256),
        "b".repeat(256),
        "c".repeat(256),
        "d".repeat(256),
    );
    let object_address = format!("{module}.aws_item.b[0]");
    let bytes = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": format!("{module}.aws_item.b"),
            "status": "pass",
            "objects": [{"object_addr": object_address, "status": "pass"}]
        }]
    }));
    assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
}

#[test]
fn sensitive_instance_ids_are_suppressed_without_hiding_unmarked_ids() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "direct",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": "secret-direct",
                "sensitive_attributes": [[{"type": "get_attr", "value": "id"}]]
            }]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "attributes",
            "provider": "hashicorp/aws",
            "instances": [{
                "attributes": {"id": "secret-attributes"},
                "sensitive_attributes": [[{"type": "get_attr", "value": "id"}]]
            }]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "attributes_flat",
            "provider": "hashicorp/aws",
            "instances": [{
                "attributes_flat": {"id": "secret-flat"},
                "sensitive_attributes": [[{"type": "get_attr", "value": "id"}]]
            }]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "whole_instance",
            "provider": "hashicorp/aws",
            "instances": [{"id": "secret-whole", "sensitive_attributes": [[]]}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "public",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": "public-id",
                "sensitive_attributes": [[{"type": "get_attr", "value": "name"}]]
            }]
        }
    ])));

    let state = parse_tf_state(&bytes).expect("sensitive identity fixtures parse");
    assert_eq!(
        state
            .resources()
            .iter()
            .map(|resource| (
                resource.address().as_str(),
                resource.id().map(String::as_str)
            ))
            .collect::<Vec<_>>(),
        vec![
            ("aws_item.direct", None),
            ("aws_item.attributes", None),
            ("aws_item.attributes_flat", None),
            ("aws_item.whole_instance", None),
            ("aws_item.public", Some("public-id")),
        ]
    );
    let rendered = format!("{state:?}");
    for secret in [
        "secret-direct",
        "secret-attributes",
        "secret-flat",
        "secret-whole",
    ] {
        assert!(!rendered.contains(secret));
    }
}

#[test]
fn sensitive_attribute_boolean_index_requires_a_typed_boolean() {
    let typed = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "typed",
            "provider": "hashicorp/aws",
            "instances": [{
                "attributes": {"id": "typed-id"},
                "sensitive_attributes": [[{
                    "type": "index",
                    "value": {"type": "bool", "value": true}
                }]]
            }]
        }
    ])));
    let parsed = parse_tf_state(&typed).expect("typed boolean index metadata parses");
    assert_eq!(parsed.resources()[0].address(), "aws_item.typed");
    assert_eq!(
        parsed.resources()[0].id().map(String::as_str),
        Some("typed-id")
    );

    let bare = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "bare",
            "provider": "hashicorp/aws",
            "instances": [{
                "attributes": {"id": "bare-id"},
                "sensitive_attributes": [[{"type": "index", "value": true}]]
            }]
        }
    ])));
    assert_eq!(parse_tf_state(&bare), Err(TfStateError::MalformedState));
}

#[test]
fn deposed_key_requires_exactly_eight_bytes() {
    assert_eq!(
        DeposedKey::try_from("deadbeef".to_owned()).as_deref(),
        Ok("deadbeef")
    );
    assert_eq!(
        DeposedKey::try_from("zzzzzzzz".to_owned()).as_deref(),
        Ok("zzzzzzzz")
    );
    assert_eq!(
        DeposedKey::try_from("éééé".to_owned()).as_deref(),
        Ok("éééé")
    );
    for invalid in ["", "1234567", "123456789"] {
        assert!(DeposedKey::try_from(invalid.to_owned()).is_err());
    }
}

#[test]
fn empty_null_and_omitted_deposed_markers_are_current_instances() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "empty_marker",
            "provider": "hashicorp/aws",
            "instances": [{"id": "empty-id", "deposed": ""}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "null_marker",
            "provider": "hashicorp/aws",
            "instances": [{"id": "null-id", "deposed": null}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "omitted_marker",
            "provider": "hashicorp/aws",
            "instances": [{"id": "omitted-id"}]
        }
    ])));
    let state = parse_tf_state(&bytes).expect("unset deposed markers describe current instances");
    assert_eq!(state.resources().len(), 3);
    for (resource, expected_id) in
        state
            .resources()
            .iter()
            .zip(["empty-id", "null-id", "omitted-id"])
    {
        assert_eq!(resource.id().map(String::as_str), Some(expected_id));
        assert_eq!(resource.deposed(), None);
    }
}

#[test]
fn instance_status_and_deposed_fields_reject_boolean_values() {
    let valid = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "empty_status",
            "provider": "hashicorp/aws",
            "instances": [{"id": "empty-id", "status": ""}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "tainted",
            "provider": "hashicorp/aws",
            "instances": [{"id": "tainted-id", "status": "tainted"}]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "deposed",
            "provider": "hashicorp/aws",
            "instances": [{"id": "old-id", "deposed": "deadbeef"}]
        }
    ])));
    let state = parse_tf_state(&valid).expect("known status and deposed values parse");
    assert_eq!(
        state.resources()[0].id().map(String::as_str),
        Some("empty-id")
    );
    assert_eq!(
        state.resources()[1].id().map(String::as_str),
        Some("tainted-id")
    );
    assert_eq!(
        state.resources()[2].deposed().map(DeposedKey::as_str),
        Some("deadbeef")
    );

    for instance in [
        json!({"id": "item-id", "status": true}),
        json!({"id": "item-id", "status": false}),
        json!({"id": "item-id", "deposed": true}),
        json!({"id": "item-id", "deposed": false}),
        json!({"id": "item-id", "deposed": 7}),
    ] {
        let bytes = encode_state_check_document(empty_state_with_resources(json!([{
            "mode": "managed", "type": "aws_item", "name": "invalid",
            "provider": "hashicorp/aws", "instances": [instance]
        }])));
        assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
    }
}

#[test]
fn sensitive_root_validates_explicit_id_and_attribute_containers_before_redaction()
-> Result<(), TfStateError> {
    let document = |id: serde_json::Value| {
        encode_state_check_document(empty_state_with_resources(json!([{
            "mode": "managed", "type": "aws_item", "name": "root",
            "provider": "hashicorp/aws",
            "instances": [{
                "id": id,
                "attributes": {"name": "item"},
                "sensitive_attributes": [[]]
            }]
        }])))
    };
    let bytes = document(json!("private-id"));
    let state = parse_tf_state(&bytes)?;
    assert!(matches!(state.resources(), [resource] if resource.id().is_none()));
    assert_eq!(
        parse_tf_state(&document(json!(42))),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(
        parse_tf_state(&document(json!(""))),
        Err(TfStateError::InvalidIdentity)
    );

    let malformed_container = encode_state_check_document(empty_state_with_resources(json!([{
        "mode": "managed", "type": "aws_item", "name": "root",
        "provider": "hashicorp/aws",
        "instances": [{
            "id": "private-id",
            "attributes": [],
            "sensitive_attributes": [[]]
        }]
    }])));
    assert_eq!(
        parse_tf_state(&malformed_container),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(parse_tf_state(&bytes)?, state);
    Ok(())
}

#[test]
fn terraform_v4_writer_check_results_accept_output_var_error_and_indexed_objects() {
    let bytes = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [],
        "check_results": [
            {
                "object_kind": "output",
                "config_addr": "output.endpoint",
                "status": "pass",
                "objects": [{"object_addr": "output.endpoint", "status": "pass"}]
            },
            {
                "object_kind": "var",
                "config_addr": "var.region",
                "status": "error",
                "objects": [{
                    "object_addr": "var.region",
                    "status": "error",
                    "failure_messages": ["invalid region"]
                }]
            },
            {
                "object_kind": "resource",
                "config_addr": "module.net.aws_bucket.b",
                "status": "pass",
                "objects": [{
                    "object_addr": "module.net[\"west\"].aws_bucket.b[0]",
                    "status": "pass"
                }]
            },
            {
                "object_kind": "resource",
                "config_addr": "module.net[0].aws_bucket.b",
                "status": "pass",
                "objects": [{
                    "object_addr": "module.net[0].aws_bucket.b[1]",
                    "status": "pass"
                }]
            }
        ]
    }));

    let state = parse_tf_state(&bytes).expect("Terraform v4 writer check results parse");
    assert_eq!(state.version(), 4);
    assert_eq!(state.serial(), 1);
    assert_eq!(state.lineage(), "L");
    assert!(state.resources().is_empty());
}

#[test]
fn terraform_v4_writer_check_rejects_wrong_indexed_module_neighbor() {
    let bytes = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": "module.net[0].aws_bucket.b",
            "status": "pass",
            "objects": [{
                "object_addr": "module.net[1].aws_bucket.b[1]",
                "status": "pass"
            }]
        }]
    }));

    assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
}

#[test]
fn escaped_provider_instance_keys_have_equal_canonical_identity() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([
        {
            "mode": "managed", "type": "aws_item", "name": "escaped",
            "instances": [{
                "id": "escaped-id",
                "provider": "provider[\"registry.terraform.io/hashicorp/aws\"].west[\"\\u0077est\"]"
            }]
        },
        {
            "mode": "managed", "type": "aws_item", "name": "literal",
            "instances": [{
                "id": "literal-id",
                "provider": "provider[\"registry.terraform.io/hashicorp/aws\"].west[\"west\"]"
            }]
        }
    ])));

    let state = parse_tf_state(&bytes).expect("equivalent escaped provider identities parse");
    assert_eq!(state.resources().len(), 2);
    assert_eq!(
        state.resources()[0].provider(),
        r#"registry.terraform.io/hashicorp/aws.west["west"]"#
    );
    assert_eq!(
        state.resources()[0].provider(),
        state.resources()[1].provider()
    );
}

#[test]
fn oversized_sensitive_provider_attribute_id_is_suppressed_after_container_validation() {
    let oversized_id = "s".repeat(1_025);
    let bytes = encode_state_check_document(empty_state_with_resources(json!([{
        "mode": "managed", "type": "aws_item", "name": "redacted_attribute",
        "provider": "hashicorp/aws",
        "instances": [{
            "attributes": {"id": oversized_id},
            "sensitive_attributes": [[{"type": "get_attr", "value": "id"}]]
        }]
    }])));

    let state = parse_tf_state(&bytes).expect("sensitive provider attribute ID is not retained");
    assert_eq!(state.resources().len(), 1);
    assert_eq!(
        state.resources()[0].address(),
        "aws_item.redacted_attribute"
    );
    assert_eq!(state.resources()[0].id(), None);
}

#[test]
fn oversized_sensitive_explicit_id_is_rejected() {
    let bytes = encode_state_check_document(empty_state_with_resources(json!([{
        "mode": "managed", "type": "aws_item", "name": "invalid_direct_id",
        "provider": "hashicorp/aws",
        "instances": [{"id": "s".repeat(1_025), "sensitive_attributes": [[]]}]
    }])));

    assert_eq!(parse_tf_state(&bytes), Err(TfStateError::InvalidIdentity));
}

#[test]
fn hcl_id_start_katakana_sound_mark_is_valid_in_declarations_dependencies_and_checks() {
    let bytes = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed",
                "type": "aws_item",
                "name": "゛bucket",
                "address": "aws_item.゛bucket",
                "provider": "hashicorp/aws",
                "instances": [{
                    "index_key": 0,
                    "id": "bucket-id",
                    "dependencies": ["aws_item.゛dependency"]
                }]
            },
            {
                "mode": "managed",
                "type": "aws_item",
                "name": "゛dependency",
                "address": "aws_item.゛dependency",
                "provider": "hashicorp/aws",
                "instances": [{"id": "dependency-id", "dependencies": []}]
            }
        ],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": "aws_item.゛bucket",
            "status": "pass",
            "objects": [{"object_addr": "aws_item.゛bucket[0]", "status": "pass"}]
        }]
    }));

    let state = parse_tf_state(&bytes).expect("U+309B is valid throughout HCL addresses");
    assert_eq!(
        state
            .resources()
            .iter()
            .map(|resource| resource.address())
            .collect::<Vec<_>>(),
        ["aws_item.゛bucket[0]", "aws_item.゛dependency"]
    );
    assert_eq!(
        state.resources()[0].id().map(String::as_str),
        Some("bucket-id")
    );
    assert_eq!(
        state.resources()[1].id().map(String::as_str),
        Some("dependency-id")
    );
}

#[test]
fn output_sensitive_flag_is_boolean_and_deprecated_flag_is_text() {
    let valid = encode_state_check_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [],
        "outputs": {
            "private": {"value": "private-output", "type": "string", "sensitive": true},
            "public": {
                "value": "public-output", "type": "string",
                "sensitive": false, "deprecated": "use replacement"
            }
        }
    }));
    let state = parse_tf_state(&valid).expect("valid output flags parse");
    assert!(state.resources().is_empty());
    let rendered = format!("{state:?}");
    assert!(!rendered.contains("private-output"));
    assert!(!rendered.contains("public-output"));

    for output in [
        json!({"value": "output", "type": "string", "sensitive": "true"}),
        json!({"value": "output", "type": "string", "sensitive": 1}),
        json!({"value": "output", "type": "string", "deprecated": true}),
    ] {
        let bytes = encode_state_check_document(json!({
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [],
            "outputs": {"value": output}
        }));
        assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
    }
}
