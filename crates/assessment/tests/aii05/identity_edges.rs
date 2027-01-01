use inventory_assessment::iac::terraform_state::{
    DeposedKey, TfCapturedState, TfMode, TfResourceLookup, TfStateError, parse_tf_state,
};
use serde_json::json;

#[test]
fn zero_instance_resources_are_valid_and_do_not_hide_sibling_resources() {
    let bytes = br#"{
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_item", "name": "empty",
                "provider": "hashicorp/aws", "instances": []
            },
            {
                "mode": "managed", "type": "aws_item", "name": "present",
                "provider": "hashicorp/aws", "instances": [{"id": "item-1"}]
            }
        ]
    }"#;

    let state = parse_tf_state(bytes).expect("zero-instance resources are valid");
    assert_eq!(state.resources().len(), 1);
    assert_eq!(state.resources()[0].address(), "aws_item.present");
    assert_eq!(state.resources()[0].mode(), TfMode::Managed);
    assert_eq!(
        state.resources()[0].id().map(String::as_str),
        Some("item-1")
    );

    let empty_only = br#"{
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "empty",
            "provider": "hashicorp/aws", "instances": []
        }]
    }"#;
    assert!(parse_tf_state(empty_only).is_ok_and(|item_state| item_state.resources().is_empty()));

    let captured = TfCapturedState::parse(bytes).expect("state capture succeeds");
    assert_eq!(
        captured.lookup_resource("aws_item.empty"),
        TfResourceLookup::Absent
    );
    assert!(matches!(
        captured.lookup_resource("aws_item.present"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("item-1")
    ));
}

#[test]
fn registry_hostname_is_consistent_in_bare_and_wrapped_provider_forms() {
    let state = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [
                {
                    "mode": "managed", "type": "custom_widget", "name": "bare",
                    "provider": "registry.example.com/acme/widget",
                    "instances": [{"id": "bare-1"}]
                },
                {
                    "mode": "managed", "type": "custom_widget", "name": "wrapped",
                    "provider": "provider[\"registry.example.com/acme/widget\"]",
                    "instances": [{"id": "wrapped-1"}]
                }
            ]
        }"#,
    )
    .expect("both valid registry provider forms parse");

    assert_eq!(state.resources().len(), 2);
    assert_eq!(
        state.resources()[0].provider(),
        "registry.example.com/acme/widget"
    );
    assert_eq!(
        state.resources()[1].provider(),
        "registry.example.com/acme/widget"
    );
}

#[test]
fn deposed_instances_are_retained_but_lookup_uses_active_and_rejects_duplicate_deposed() {
    let valid = br#"{
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": [
                {"id": "old-1", "deposed": "zzzzzzzz"},
                {"id": "old-2", "deposed": "abcdefgh"},
                {"id": "current-1"}
            ]
        }]
    }"#;
    let captured = TfCapturedState::parse(valid).expect("active and deposed instances parse");
    assert_eq!(captured.state().resources().len(), 3);
    assert_eq!(
        captured.state().resources()[0]
            .deposed()
            .map(DeposedKey::as_str),
        Some("zzzzzzzz")
    );
    assert_eq!(
        captured.state().resources()[1]
            .deposed()
            .map(DeposedKey::as_str),
        Some("abcdefgh")
    );
    assert_eq!(
        captured.lookup_resource("aws_item.bucket"),
        TfResourceLookup::Managed(&captured.state().resources()[2])
    );
    assert!(matches!(
        captured.lookup_resource("aws_item.bucket"),
        TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("current-1") && resource.deposed().is_none()
    ));

    let duplicate_deposed = br#"{
        "version": 4,
        "serial": 2,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": [
                {"id": "old-1", "deposed": "zzzzzzzz"},
                {"id": "old-2", "deposed": "zzzzzzzz"}
            ]
        }]
    }"#;
    assert_eq!(
        TfCapturedState::parse(duplicate_deposed),
        Err(TfStateError::InvalidIdentity)
    );
    assert!(matches!(
        captured.lookup_resource("aws_item.bucket"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("current-1")
    ));
    for deposed in ["1234567", "123456789"] {
        let invalid_key = serde_json::to_vec(&json!({
            "version": 4,
            "serial": 4,
            "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "aws_item", "name": "bucket",
                "provider": "hashicorp/aws",
                "instances": [{"id": "old-1", "deposed": deposed}]
            }]
        }))
        .expect("complete invalid-key fixture serializes");
        assert_eq!(
            TfCapturedState::parse(&invalid_key),
            Err(TfStateError::InvalidIdentity)
        );
    }

    let duplicate_active = br#"{
        "version": 4,
        "serial": 3,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "provider": "hashicorp/aws",
            "instances": [
                {"id": "current-1"},
                {"id": "current-2"}
            ]
        }]
    }"#;
    for (serial, deposed) in [(5, "zzzzzzzz"), (6, "abcdefgh")] {
        let distinct_deposed = serde_json::to_vec(&json!({
            "version": 4,
            "serial": serial,
            "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "aws_item", "name": "bucket",
                "provider": "hashicorp/aws",
                "instances": [
                {"id": "old-1", "deposed": "zzzzzzzz"},
                {"id": "old-2", "deposed": deposed}
                ]
            }]
        }))
        .expect("complete distinct-key fixture serializes");
        if deposed == "zzzzzzzz" {
            assert_eq!(
                TfCapturedState::parse(&distinct_deposed),
                Err(TfStateError::InvalidIdentity)
            );
        } else {
            let distinct = TfCapturedState::parse(&distinct_deposed)
                .expect("different valid deposed keys are retained");
            assert_eq!(distinct.state().resources().len(), 2);
            assert_eq!(
                distinct.state().resources()[1]
                    .deposed()
                    .map(DeposedKey::as_str),
                Some("abcdefgh")
            );
        }
    }
    assert_eq!(
        TfCapturedState::parse(duplicate_active),
        Err(TfStateError::InvalidIdentity)
    );
    assert!(matches!(
        captured.lookup_resource("aws_item.bucket"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("current-1")
    ));
}

#[test]
fn module_interpolation_is_rejected_but_escaped_interpolation_is_canonical() {
    let valid = br#"{
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "module": "module.m", "provider": "hashicorp/aws",
            "instances": [{"id": "item-1"}]
        }]
    }"#;
    assert!(parse_tf_state(valid).is_ok());

    let unescaped = br#"{
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "module": "module.m[\"${x}\"]", "provider": "hashicorp/aws",
            "instances": [{"id": "item-1"}]
        }]
    }"#;
    assert_eq!(
        parse_tf_state(unescaped),
        Err(TfStateError::InvalidIdentity)
    );
    assert!(parse_tf_state(valid).is_ok());

    let escaped = serde_json::to_vec(&json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_item", "name": "bucket",
            "module": r#"module.m["$${x}"]"#,
            "provider": "hashicorp/aws",
            "instances": [{"id": "item-1"}],
        }],
    }))
    .expect("fixture serializes");
    let captured = TfCapturedState::parse(&escaped).expect("escaped key parses");
    assert!(matches!(
        captured.lookup_resource(r#"module.m["$${x}"].aws_item.bucket"#),
        TfResourceLookup::Managed(resource)
            if resource.address() == r#"module.m["$${x}"].aws_item.bucket"#
                && resource.id().map(String::as_str) == Some("item-1")

    ));
}
