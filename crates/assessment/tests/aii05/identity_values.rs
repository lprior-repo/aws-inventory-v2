use super::*;

#[test]
fn managed_instances_without_provider_ids_retain_address_and_key() {
    let legacy = parse_tf_state(
        br#"{"version":4,"serial":4,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"legacy","provider":"hashicorp/aws","instances":[{"attributes":{"bucket":"legacy"}}]}]}"#,
    );
    assert!(matches!(
        legacy,
        Ok(state)
            if state.resources().len() == 1
                && resource_identity_matches(
                    &state.resources()[0],
                    "aws_s3_bucket.legacy",
                    "hashicorp/aws",
                    "aws_s3_bucket",
                    TfMode::Managed,
                    None,
                    None,
                    None,
                )
    ));

    let parsed = parse_tf_state(
        br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"kubernetes_manifest","name":"object","provider":"hashicorp/kubernetes","instances":[{"index_key":"west","schema_version":1,"attributes":{"manifest":{"apiVersion":"v1"},"object":{"metadata":{"name":"object"}}}}]}]}"#,
    );
    assert!(matches!(
        parsed,
        Ok(state)
            if state.resources().len() == 1
                && resource_identity_matches(
                    &state.resources()[0],
                    "kubernetes_manifest.object[\"west\"]",
                    "hashicorp/kubernetes",
                    "kubernetes_manifest",
                    TfMode::Managed,
                    Some(&TfInstanceKey::Key("west".to_owned())),
                    None,
                    None,
                )
    ));
}

#[test]
fn provider_attribute_ids_are_optional_inventory_metadata() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4, "serial": 8, "lineage": "L",
        "resources": [{
            "mode": "managed", "type": "aws_s3_bucket", "name": "assets",
            "provider": "hashicorp/aws",
            "instances": [
                {"attributes": {"id": 42}},
                {"deposed": "deadbeef", "attributes": {"id": null}}
            ]
        }]
    }))?;
    let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
    assert_eq!(parsed.resources().len(), 2);
    assert_eq!(parsed.resources()[0].address(), "aws_s3_bucket.assets");
    assert_eq!(parsed.resources()[0].id(), None);
    assert_eq!(parsed.resources()[0].deposed(), None);
    assert_eq!(parsed.resources()[1].address(), "aws_s3_bucket.assets");
    assert_eq!(parsed.resources()[1].id(), None);
    assert_eq!(
        parsed.resources()[1].deposed().map(DeposedKey::as_str),
        Some("deadbeef")
    );
    let captured = TfCapturedState::parse(&bytes).map_err(|error| format!("{error:?}"))?;
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.assets"),
        TfResourceLookup::Managed(resource) if resource.id().is_none()
    ));
    Ok(())
}

#[test]
fn explicit_null_ids_fail_before_sensitive_redaction_and_do_not_poison_replay() -> Result<(), String>
{
    let accepted = TerraformCoverage::Complete(
        TfCapturedState::parse(ACCEPTED).map_err(|error| format!("{error:?}"))?,
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(ACCEPTED)),
        accepted
    );
    let rejected =
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState));
    for redaction in [
        None,
        Some(json!([[]])),
        Some(json!([[{"type": "get_attr", "value": "id"}]])),
    ] {
        let mut instance = json!({"id": null});
        if let Some(sensitive_attributes) = redaction {
            instance["sensitive_attributes"] = sensitive_attributes;
        }
        let bytes = encode_state(json!({
            "mode": "managed", "type": "aws_s3_bucket", "name": "null_id",
            "provider": "hashicorp/aws", "instances": [instance],
        }))?;
        assert_eq!(parse_tf_state(&bytes), Err(TfStateError::MalformedState));
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            rejected
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(ACCEPTED)),
            accepted
        );
    }
    Ok(())
}

#[test]
fn unusable_provider_attribute_ids_are_absent_through_parse_and_consumer_replay()
-> Result<(), String> {
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    assert!(matches!(accepted, TerraformCoverage::Complete(_)));
    for provider_id in [" \t ".to_owned(), filled("x", 1025)] {
        for attribute_field in ["attributes", "attributes_flat"] {
            let attributes = json!({"id": provider_id});
            let instance = match attribute_field {
                "attributes" => json!({"attributes": attributes}),
                "attributes_flat" => json!({"attributes_flat": attributes}),
                _ => continue,
            };
            let bytes = encode_state(json!({
                "mode": "managed", "type": "aws_s3_bucket", "name": "provider_id",
                "provider": "hashicorp/aws", "instances": [instance],
            }))?;
            let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
            assert_eq!(parsed.resources().len(), 1);
            assert_eq!(parsed.resources()[0].address(), "aws_s3_bucket.provider_id");
            assert_eq!(parsed.resources()[0].id(), None);
            let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
            assert!(matches!(
                &coverage,
                TerraformCoverage::Complete(captured)
                    if captured.state() == &parsed
                        && matches!(
                            captured.lookup_resource("aws_s3_bucket.provider_id"),
                            TfResourceLookup::Managed(resource) if resource.id().is_none()
                        )
            ));
            assert_eq!(
                classify_state_source(StateFileEvidence::Readable(&bytes)),
                coverage
            );
            assert_eq!(
                classify_state_source(StateFileEvidence::Readable(ACCEPTED)),
                accepted
            );
        }
    }
    Ok(())
}

#[test]
fn matching_direct_and_attribute_id_is_accepted() -> Result<(), String> {
    let parsed = parse_tf_state(
        br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1","attributes":{"id":"b-1"}}]}]}"#,
    );
    expect_parsed(
        parsed,
        parse_tf_state(
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1","attributes":{"id":"b-1"}}]}]}"#,
        )
        .expect("direct and attribute identity fixture parses"),
    )
}

#[test]
fn empty_attribute_ids_are_absent_but_direct_empty_ids_are_invalid() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4, "serial": 4, "lineage": "L",
        "resources": [
            {"mode":"managed","type":"aws_s3_bucket","name":"nested","provider":"hashicorp/aws","instances":[{"attributes":{"id":""}}]},
            {"mode":"managed","type":"aws_s3_bucket","name":"flat","provider":"hashicorp/aws","instances":[{"attributes_flat":{"id":""}}]}
        ]
    }))?;
    let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
    assert_eq!(parsed.resources().len(), 2);
    assert_eq!(parsed.resources()[0].address(), "aws_s3_bucket.nested");
    assert_eq!(parsed.resources()[0].id(), None);
    assert_eq!(parsed.resources()[1].address(), "aws_s3_bucket.flat");
    assert_eq!(parsed.resources()[1].id(), None);
    expect_error_after_success(
        br#"{"version":4,"serial":4,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"nested","provider":"hashicorp/aws","instances":[{"id":""}]}]}"#,
        TfStateError::InvalidIdentity,
    )
}

#[test]
fn legacy_flat_id_and_attribute_conflicts_are_handled() {
    let legacy = parse_tf_state(
        br#"{"version":4,"serial":4,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"legacy","provider":"hashicorp/aws","instances":[{"attributes_flat":{"id":"legacy-1"}}]}]}"#,
    );
    assert!(matches!(
        legacy,
        Ok(state) if state.resources()[0].address() == "aws_s3_bucket.legacy"
            && state.resources()[0].id().map(String::as_str) == Some("legacy-1")
    ));
    let conflicting = br#"{"version":4,"serial":4,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"legacy","provider":"hashicorp/aws","instances":[{"id":"direct","attributes":{"id":"nested"}}]}]}"#;
    assert_eq!(
        expect_error_after_success(conflicting, TfStateError::InvalidIdentity),
        Ok(())
    );
}

#[test]
fn provider_aliases_and_unicode_idna_namespace_preserve_public_identity() -> Result<(), String> {
    for (provider, normalized) in [
        (
            r#"provider["registry.terraform.io/hashicorp/aws"].café"#,
            "registry.terraform.io/hashicorp/aws.café",
        ),
        ("hashicorp/aws.café", "hashicorp/aws.café"),
        ("hashicorp/äws", "hashicorp/xn--ws-uia"),
    ] {
        let bytes = encode_state(json!({
            "mode":"managed","type":"aws_s3_bucket","name":"b",
            "provider":provider,"instances":[{"id":"b-1"}]
        }))?;
        expect_parsed(parse_tf_state(&bytes), single_managed_state(normalized))?;
    }

    let valid = encode_state(json!({
        "mode":"managed","type":"custom_widget","name":"unicode",
        "provider":r#"provider["registry.opentofu.org/café/widget"]"#,
        "instances":[{"index_key":"west","id":"widget-1"}]
    }))?;
    let parsed = parse_tf_state(&valid).map_err(|error| format!("{error:?}"))?;
    assert_eq!(parsed.resources().len(), 1);
    assert!(resource_identity_matches(
        &parsed.resources()[0],
        "custom_widget.unicode[\"west\"]",
        "registry.opentofu.org/xn--caf-dma/widget",
        "custom_widget",
        TfMode::Managed,
        Some(&TfInstanceKey::Key("west".to_owned())),
        Some("widget-1"),
        None,
    ));
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(captured)
            if captured.state() == &parsed
                && matches!(
                    captured.lookup_resource("custom_widget.unicode[\"west\"]"),
                    TfResourceLookup::Managed(resource)
                        if resource_identity_matches(
                            resource,
                            "custom_widget.unicode[\"west\"]",
                            "registry.opentofu.org/xn--caf-dma/widget",
                            "custom_widget",
                            TfMode::Managed,
                            Some(&TfInstanceKey::Key("west".to_owned())),
                            Some("widget-1"),
                            None,
                        )
                )
    ));

    let malformed = encode_state(json!({
        "mode":"managed","type":"custom_widget","name":"unicode",
        "provider":r#"provider["registry.opentofu.org/café_/widget"]"#,
        "instances":[{"index_key":"west","id":"widget-1"}]
    }))?;
    assert_eq!(
        parse_tf_state(&malformed),
        Err(TfStateError::InvalidIdentity)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&malformed)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&valid)),
        accepted
    );
    Ok(())
}
