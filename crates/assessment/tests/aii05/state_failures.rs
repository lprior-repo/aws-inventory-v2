use super::*;

#[test]
fn public_empty_module_matches_absent_root_evidence_exactly() -> Result<(), String> {
    let absent_module = encode_state(json!({
        "mode": "managed",
        "type": "aws_item",
        "name": "root",
        "provider": "hashicorp/aws",
        "instances": [{"id": "root-id"}],
    }))?;
    let empty_module = encode_state(json!({
        "mode": "managed",
        "type": "aws_item",
        "name": "root",
        "module": "",
        "provider": "hashicorp/aws",
        "instances": [{"id": "root-id"}],
    }))?;

    assert_eq!(
        parse_tf_state(&empty_module),
        parse_tf_state(&absent_module)
    );
    let absent = classify_state_source(StateFileEvidence::Readable(&absent_module));
    let empty = classify_state_source(StateFileEvidence::Readable(&empty_module));

    assert_eq!(empty, absent);
    assert!(matches!(
        &absent,
        TerraformCoverage::Complete(captured)
            if captured.state().version() == 4
                && captured.state().serial() == 7
                && captured.state().lineage() == "L"
                && captured.state().resources().len() == 1
                && resource_identity_matches(
                    &captured.state().resources()[0],
                    "aws_item.root",
                    "hashicorp/aws",
                    "aws_item",
                    TfMode::Managed,
                    None,
                    Some("root-id"),
                    None,
                )
                && matches!(
                    captured.lookup_resource("aws_item.root"),
                    TfResourceLookup::Managed(resource)
                        if resource.address() == "aws_item.root"
                            && resource.provider() == "hashicorp/aws"
                            && resource.resource_type() == "aws_item"
                            && resource.mode() == TfMode::Managed
                            && resource.id().map(String::as_str) == Some("root-id")
                )
    ));
    Ok(())
}

#[test]
fn public_changed_state_recovers_after_invalid_resource_shape() -> Result<(), String> {
    let accepted = classify_state_source(StateFileEvidence::Readable(ACCEPTED));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(captured) if captured.state() == &validated_state()
    ));

    let invalid = br#"{"version":4,"serial":7,"lineage":"L","resources":{}}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(invalid)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );

    let changed_bytes = encode_state(json!({
        "mode": "managed",
        "type": "aws_s3_bucket",
        "name": "changed",
        "provider": "hashicorp/aws",
        "instances": [{"index_key": 1, "id": "changed-id"}],
    }))?;
    let recovered = classify_state_source(StateFileEvidence::Readable(&changed_bytes));
    assert_ne!(recovered, accepted);
    assert!(matches!(
        &recovered,
        TerraformCoverage::Complete(captured)
            if captured.state().version() == 4
                && captured.state().serial() == 7
                && captured.state().lineage() == "L"
                && captured.state().resources().len() == 1
                && resource_identity_matches(
                    &captured.state().resources()[0],
                    "aws_s3_bucket.changed[1]",
                    "hashicorp/aws",
                    "aws_s3_bucket",
                    TfMode::Managed,
                    Some(&TfInstanceKey::Index(1)),
                    Some("changed-id"),
                    None,
                )
                && matches!(
                    captured.lookup_resource("aws_s3_bucket.changed[1]"),
                    TfResourceLookup::Managed(resource)
                        if resource.address() == "aws_s3_bucket.changed[1]"
                            && resource.id().map(String::as_str) == Some("changed-id")
                )
                && captured.lookup_resource("aws_s3_bucket.b[0]") == TfResourceLookup::Absent
    ));
    Ok(())
}

#[test]
fn schema_version_and_instance_status_are_validated_without_stale_state() -> Result<(), String> {
    assert_eq!(accepted_state(), Ok(validated_state()));
    for instance in [
        json!({"id": "b-1"}),
        json!({"id": "b-1", "schema_version": 0}),
        json!({"id": "b-1", "schema_version": 9, "status": ""}),
        json!({"id": "b-1", "schema_version": 0, "status": "tainted"}),
    ] {
        let bytes = encode_state(json!({
            "mode": "managed", "type": "aws_item", "name": "b",
            "provider": "hashicorp/aws", "instances": [instance],
        }))?;
        assert!(parse_tf_state(&bytes).is_ok());
    }
    for (instance, expected) in [
        (
            json!({"id": "b-1", "schema_version": "0"}),
            TfStateError::MalformedState,
        ),
        (
            json!({"id": "b-1", "schema_version": -1}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"id": "b-1", "status": "unknown"}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"id": "b-1", "status": "ready"}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"id": "b-1", "status": 7}),
            TfStateError::MalformedState,
        ),
    ] {
        let bytes = encode_state(json!({
            "mode": "managed", "type": "aws_item", "name": "b",
            "provider": "hashicorp/aws", "instances": [instance],
        }))?;
        expect_error_after_success(&bytes, expected)?;
    }
    expect_error_after_success(
        br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1","schema_version":18446744073709551616}]}]}"#,
        TfStateError::InvalidIdentity,
    )?;
    Ok(())
}

#[test]
fn malformed_versions_are_parse_failures_without_partial_state() {
    assert_eq!(accepted_state(), Ok(validated_state()));
    let cases: &[&[u8]] = &[
        br#"{"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":-1,"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":4.0,"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":"4","serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":null,"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":true,"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":18446744073709551616,"serial":7,"lineage":"L","resources":[]}"#,
        br#"{"version":4,"serial":7,"lineage":"L","resources":{}}"#,
    ];
    for bytes in cases {
        assert_eq!(
            parse_tf_state(bytes).map(|state| state.resources().len()),
            Err(TfStateError::MalformedState)
        );
    }
    assert_eq!(accepted_state(), Ok(validated_state()));
}

#[test]
fn malformed_identity_boundaries_are_rejected_atomically() -> Result<(), String> {
    let mut cases = vec![
        (
            json!({"version":4,"serial":7,"lineage":"","resources":[]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"unknown","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":""}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":"bad\nid"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"provider[\"registry.terraform.io/only\"]","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","address":"data.aws_item.b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","module":"module.net[0]..module.app","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"},{"id":"b-2"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"provider[\"registry.example.com/acme/widget\"].bad-alias[x]","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1","attributes":{"id":"b-2"}}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"id":7}]}]}),
            TfStateError::MalformedState,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":7,"instances":[{"id":"b-1"}]}]}),
            TfStateError::MalformedState,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","instances":[{"id":"b-1"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"b-1"}]},{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"b-2"}]}]}),
            TfStateError::InvalidIdentity,
        ),
        (
            json!({"version":-1,"serial":7,"lineage":"L","resources":[]}),
            TfStateError::MalformedState,
        ),
        (json!([]), TfStateError::MalformedState),
    ];
    for (document, expected) in cases.drain(..) {
        let bytes = encode_document(document)?;
        expect_error_after_success(&bytes, expected)?;
    }
    Ok(())
}
