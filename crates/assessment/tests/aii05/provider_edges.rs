use super::*;

#[test]
fn provider_display_hostname_preserves_unicode_and_rejects_invalid_labels() {
    use inventory_assessment::iac::terraform_coverage::{
        CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
    };
    let state = |host: &str| {
        json!({
            "version": 4, "serial": 3, "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "custom_widget", "name": "unicode",
                "provider": format!("provider[\"{host}/acme/widget\"]"),
                "instances": [{"id": "unicode-1"}]
            }]
        })
        .to_string()
    };
    let valid = state("bücher.example");
    let invalid = state("bücher..example");
    let accepted = || {
        let parsed = parse_tf_state(valid.as_bytes()).expect("valid display hostname");
        assert_eq!(
            parsed.resources()[0].provider(),
            "bücher.example/acme/widget"
        );
        let TerraformCoverage::Complete(capture) =
            classify_state_source(StateFileEvidence::Readable(valid.as_bytes()))
        else {
            panic!("display hostname did not produce a capture");
        };
        assert_eq!(capture.state(), &parsed);
    };
    accepted();
    assert_eq!(
        parse_tf_state(invalid.as_bytes()),
        Err(TfStateError::InvalidIdentity)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(invalid.as_bytes())),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
    accepted();
}

#[test]
fn instance_level_provider_sources_preserve_authority_and_identity() {
    let parsed = parse_tf_state(
        br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"west\"]","id":"bucket-west"}]}]}"#,
    );
    assert!(matches!(
        parsed,
        Ok(state)
            if state.resources()[0].provider() == "registry.opentofu.org/hashicorp/aws.regional[\"west\"]"
                && state.resources()[0].address() == "aws_s3_bucket.regional[\"west\"]"
                && state.resources()[0].id().map(String::as_str) == Some("bucket-west")
    ));
}

#[test]
fn instance_provider_alias_wrapper_and_numeric_namespace_are_accepted() {
    let parsed = parse_tf_state(
        br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].provider[\"west\"]"},{"index_key":"east","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].provider[\"east\"]"}]},{"mode":"managed","type":"custom_widget","name":"numeric","provider":"provider[\"registry.example.com/123/widget\"]","instances":[{"id":"widget-1"}]}]}"#,
    );
    assert!(matches!(
        parsed,
        Ok(state)
            if state.resources()[0].provider() == r#"registry.opentofu.org/hashicorp/aws.provider["west"]"#
                && state.resources()[1].provider() == r#"registry.opentofu.org/hashicorp/aws.provider["east"]"#
                && state.resources()[2].provider() == "registry.example.com/123/widget"
    ));
    let keyed_alias = parse_tf_state(
        br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].provider[\"west\"]"}]}]}"#,
    );
    assert!(matches!(
        keyed_alias,
        Ok(state) if state.resources().len() == 1
            && resource_identity_matches(
                &state.resources()[0],
                "aws_s3_bucket.regional[\"west\"]",
                r#"registry.opentofu.org/hashicorp/aws.provider["west"]"#,
                "aws_s3_bucket",
                TfMode::Managed,
                Some(&TfInstanceKey::Key("west".to_owned())),
                None,
                None,
            )
    ));
}

#[test]
fn instances_with_different_provider_configurations_are_rejected() -> Result<(), String> {
    let invalid = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"west\"]","id":"bucket-west"},{"index_key":"east","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].other[\"east\"]","id":"bucket-east"}]}]}"#;
    expect_error_after_success(invalid, TfStateError::InvalidIdentity)?;
    let valid = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"west\"]","id":"bucket-west"},{"index_key":"east","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"east\"]","id":"bucket-east"}]}]}"#;
    let state = parse_tf_state(valid).map_err(|error| error.to_string())?;
    assert!(
        state
            .resources()
            .iter()
            .map(|resource| resource.provider().as_str())
            .eq([
                r#"registry.opentofu.org/hashicorp/aws.regional["west"]"#,
                r#"registry.opentofu.org/hashicorp/aws.regional["east"]"#,
            ])
    );
    let missing = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"west\"]","id":"bucket-west"},{"index_key":"east","id":"bucket-east"}]}]}"#;
    expect_error_after_success(missing, TfStateError::InvalidIdentity)
}

#[test]
fn provider_configuration_aliases_and_numeric_namespace_are_validated() {
    let conflicting_aliases = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"regional","instances":[{"provider":"provider[\"registry.terraform.io/hashicorp/aws.west\"].provider[\"east\"]"}]}]}"#;
    assert_eq!(
        parse_tf_state(conflicting_aliases),
        Err(TfStateError::InvalidIdentity)
    );
    let numeric_namespace = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"custom_widget","name":"numeric","provider":"provider[\"registry.example.com/123/widget\"]","instances":[{"id":"widget-1"}]}]}"#;
    assert!(matches!(
        parse_tf_state(numeric_namespace),
        Ok(state) if state.resources()[0].provider() == "registry.example.com/123/widget"
    ));
    for (provider, normalized) in [
        (
            r#"provider["registry.terraform.io/hashicorp/aws"].provider["west"]"#,
            r#"registry.terraform.io/hashicorp/aws.provider["west"]"#,
        ),
        (
            r#"provider["registry.terraform.io/hashicorp/aws.west"]"#,
            "registry.terraform.io/hashicorp/aws.west",
        ),
    ] {
        let state = json!({
            "version": 4, "serial": 3, "lineage": "L", "resources": [{
                "mode": "managed", "type": "aws_item", "name": "b",
                "instances": [{"id": "b-1", "provider": provider}]
            }]
        })
        .to_string();
        assert!(matches!(
            parse_tf_state(state.as_bytes()),
            Ok(parsed)
                if parsed.resources().len() == 1
                    && resource_identity_matches(
                        &parsed.resources()[0],
                        "aws_item.b",
                        normalized,
                        "aws_item",
                        TfMode::Managed,
                        None,
                        Some("b-1"),
                        None,
                    )
        ));
    }
}

#[test]
fn aliasless_keyed_instance_provider_is_rejected_alias_accepts_and_recovers() -> Result<(), String>
{
    let state = |provider: &str| {
        encode_state(json!({
            "mode": "managed",
            "type": "aws_item",
            "name": "bucket",
            "instances": [{"id": "bucket-1", "provider": provider}],
        }))
    };
    let aliasless = state(r#"provider["registry.opentofu.org/hashicorp/aws"][0]"#)?;
    expect_error_after_success(&aliasless, TfStateError::InvalidIdentity)?;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&aliasless)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
    let aliasless_scoped = state(r#"provider["registry.opentofu.org/hashicorp/aws"]regional[0]"#)?;
    expect_error_after_success(&aliasless_scoped, TfStateError::InvalidIdentity)?;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&aliasless_scoped)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );

    let aliased = state(r#"provider["registry.opentofu.org/hashicorp/aws"].regional[0]"#)?;
    let parsed = parse_tf_state(&aliased).map_err(|error| error.to_string())?;
    assert!(matches!(
        parsed.resources(),
        [resource]
            if resource.address() == "aws_item.bucket"
                && resource.provider() == "registry.opentofu.org/hashicorp/aws.regional[0]"
                && resource.id().map(String::as_str) == Some("bucket-1")
    ));
    let TerraformCoverage::Complete(captured) =
        classify_state_source(StateFileEvidence::Readable(&aliased))
    else {
        return Err("valid aliased provider did not produce a consumer capture".to_owned());
    };
    assert!(matches!(
        captured.lookup_resource("aws_item.bucket"),
        TfResourceLookup::Managed(resource)
            if resource.provider() == "registry.opentofu.org/hashicorp/aws.regional[0]"
                && resource.id().map(String::as_str) == Some("bucket-1")
    ));
    Ok(())
}

#[test]
fn keyed_terraform_and_custom_instance_provider_addresses_require_aliases() -> Result<(), String> {
    for (resource_type, aliasless, aliased, expected_provider) in [
        (
            "aws_item",
            r#"provider["registry.terraform.io/hashicorp/aws"]["west"]"#,
            r#"provider["registry.terraform.io/hashicorp/aws"].regional["west"]"#,
            r#"registry.terraform.io/hashicorp/aws.regional["west"]"#,
        ),
        (
            "custom_widget",
            r#"provider["registry.example.com/acme/widget"]["west"]"#,
            r#"provider["registry.example.com/acme/widget"].regional["west"]"#,
            r#"registry.example.com/acme/widget.regional["west"]"#,
        ),
    ] {
        let state = |provider: &str| {
            encode_state(json!({
                "mode": "managed",
                "type": resource_type,
                "name": "bucket",
                "instances": [{"id": "bucket-1", "provider": provider}],
            }))
        };
        let invalid = state(aliasless)?;
        expect_error_after_success(&invalid, TfStateError::InvalidIdentity)?;
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&invalid)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
        );

        let valid = state(aliased)?;
        let parsed = parse_tf_state(&valid).map_err(|error| error.to_string())?;
        assert!(matches!(
            parsed.resources(),
            [resource] if resource.provider() == expected_provider
                && resource.id().map(String::as_str) == Some("bucket-1")
        ));
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&valid)),
            TerraformCoverage::Complete(
                TfCapturedState::parse(&valid).map_err(|error| error.to_string())?
            )
        );
    }
    Ok(())
}

#[test]
fn instance_provider_is_rejected_when_resource_provider_disagrees() {
    let bytes = br#"{"version":4,"serial":6,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"bucket","provider":"provider[\"registry.terraform.io/hashicorp/aws\"]","instances":[{"id":"bucket-1","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"]"}]}]}"#;
    assert_eq!(parse_tf_state(bytes), Err(TfStateError::InvalidIdentity));
}

#[test]
fn instance_provider_override_does_not_replace_resource_fallback() -> Result<(), String> {
    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_item", "name": "bucket",
        "provider": r#"provider["registry.opentofu.org/hashicorp/aws.regional"]"#,
        "instances": [
            {"index_key": 2, "id": "bucket-2"},
            {"index_key": 0, "id": "bucket-0"},
            {
                "index_key": 1, "id": "bucket-1",
                "provider": r#"provider["registry.opentofu.org/hashicorp/aws"].regional["east"]"#,
            },
        ],
    }))?;
    let captured = TfCapturedState::parse(&bytes).map_err(|error| error.to_string())?;
    let expected = [
        (
            "aws_item.bucket[2]",
            "registry.opentofu.org/hashicorp/aws.regional",
            Some(&TfInstanceKey::Index(2)),
            Some("bucket-2"),
        ),
        (
            "aws_item.bucket[0]",
            "registry.opentofu.org/hashicorp/aws.regional",
            Some(&TfInstanceKey::Index(0)),
            Some("bucket-0"),
        ),
        (
            "aws_item.bucket[1]",
            r#"registry.opentofu.org/hashicorp/aws.regional["east"]"#,
            Some(&TfInstanceKey::Index(1)),
            Some("bucket-1"),
        ),
    ];
    assert_eq!(captured.state().resources().len(), expected.len());
    for (resource, (address, provider, key, id)) in
        captured.state().resources().iter().zip(expected)
    {
        assert!(resource_identity_matches(
            resource,
            address,
            provider,
            "aws_item",
            TfMode::Managed,
            key,
            id,
            None,
        ));
        assert!(matches!(
            captured.lookup_resource(address),
            TfResourceLookup::Managed(found) if found == resource
        ));
    }
    Ok(())
}

#[test]
fn hcl_id_start_katakana_sound_mark_is_preserved_by_declaration_and_lookup() {
    let valid = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"\u309bbucket","provider":"hashicorp/aws","instances":[{"id":"mark-1"}]}]}"#;
    let parsed = parse_tf_state(valid).expect("U+309B is a valid HCL identifier start");
    assert!(
        parsed.resources().len() == 1
            && resource_identity_matches(
                &parsed.resources()[0],
                "aws_item.゛bucket",
                "hashicorp/aws",
                "aws_item",
                TfMode::Managed,
                None,
                Some("mark-1"),
                None,
            )
    );
    let TerraformCoverage::Complete(captured) =
        classify_state_source(StateFileEvidence::Readable(valid))
    else {
        panic!("valid U+309B resource did not produce a consumer capture");
    };
    assert_eq!(captured.state(), &parsed);
    assert!(matches!(
        captured.lookup_resource("aws_item.゛bucket"),
        TfResourceLookup::Managed(resource)
            if resource_identity_matches(
                resource,
                parsed.resources()[0].address(),
                parsed.resources()[0].provider(),
                parsed.resources()[0].resource_type(),
                parsed.resources()[0].mode(),
                parsed.resources()[0].instance_key(),
                parsed.resources()[0].id().map(String::as_str),
                parsed.resources()[0].deposed().map(DeposedKey::as_str),
            )
                && resource.address() == "aws_item.゛bucket"
                && resource.id().map(String::as_str) == Some("mark-1")
    ));
}

#[test]
fn thai_hcl_identifier_is_preserved_by_parse_and_consumer_lookup() {
    let valid = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"\u0e33bucket","provider":"hashicorp/aws","instances":[{"id":"thai-1"}]}]}"#;
    let parsed = parse_tf_state(valid).expect("U+0E33 is a valid HCL identifier start");
    assert!(
        parsed.resources().len() == 1
            && resource_identity_matches(
                &parsed.resources()[0],
                "aws_item.ำbucket",
                "hashicorp/aws",
                "aws_item",
                TfMode::Managed,
                None,
                Some("thai-1"),
                None,
            )
    );
    let TerraformCoverage::Complete(captured) =
        classify_state_source(StateFileEvidence::Readable(valid))
    else {
        panic!("valid U+0E33 resource did not produce a consumer capture");
    };
    assert_eq!(captured.state(), &parsed);
    assert!(matches!(
        captured.lookup_resource("aws_item.ำbucket"),
        TfResourceLookup::Managed(resource)
            if resource_identity_matches(
                resource,
                parsed.resources()[0].address(),
                parsed.resources()[0].provider(),
                parsed.resources()[0].resource_type(),
                parsed.resources()[0].mode(),
                parsed.resources()[0].instance_key(),
                parsed.resources()[0].id().map(String::as_str),
                parsed.resources()[0].deposed().map(DeposedKey::as_str),
            )
                && resource.address() == "aws_item.ำbucket"
                && resource.id().map(String::as_str) == Some("thai-1")
    ));

    let invalid = br#"{"version":4,"serial":3,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"\u0e34bucket","provider":"hashicorp/aws","instances":[{"id":"invalid-1"}]}]}"#;
    assert_eq!(parse_tf_state(invalid), Err(TfStateError::InvalidIdentity));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(invalid)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
}
