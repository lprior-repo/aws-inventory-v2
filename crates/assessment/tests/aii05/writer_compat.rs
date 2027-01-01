use super::*;

#[test]
fn writer_status_empty_is_valid_and_ready_is_rejected() -> Result<(), String> {
    let empty_status = encode_state(json!({
        "mode": "managed", "type": "aws_item", "name": "empty_status",
        "provider": "hashicorp/aws",
        "instances": [{"id": "empty-status-id", "status": ""}],
    }))?;
    let parsed = parse_tf_state(&empty_status).map_err(|error| format!("{error:?}"))?;
    assert_eq!(parsed.resources().len(), 1);
    assert_eq!(parsed.resources()[0].address(), "aws_item.empty_status");
    assert_eq!(
        parsed.resources()[0].id().map(String::as_str),
        Some("empty-status-id")
    );
    let coverage = classify_state_source(StateFileEvidence::Readable(&empty_status));
    assert!(matches!(
        coverage,
        TerraformCoverage::Complete(captured)
            if captured.state() == &parsed
                && matches!(
                    captured.lookup_resource("aws_item.empty_status"),
                    TfResourceLookup::Managed(resource)
                        if resource.address() == "aws_item.empty_status"
                            && resource.id().map(String::as_str) == Some("empty-status-id")
                )
    ));

    let ready = encode_state(json!({
        "mode": "managed", "type": "aws_item", "name": "ready",
        "provider": "hashicorp/aws",
        "instances": [{"id": "ready-id", "status": "ready"}],
    }))?;
    assert_public_failure_recovers_projection(
        &ready,
        TfStateError::InvalidIdentity,
        &classify_state_source(StateFileEvidence::Readable(ACCEPTED)),
    );
    Ok(())
}

#[test]
fn writer_skip_destroy_accepts_booleans_and_rejects_other_types() -> Result<(), String> {
    let bytes = encode_document(json!({
        "version": 4,
        "serial": 7,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_item", "name": "skip_true",
                "provider": "hashicorp/aws",
                "instances": [{"id": "true-id", "skip_destroy": true}]
            },
            {
                "mode": "managed", "type": "aws_item", "name": "skip_false",
                "provider": "hashicorp/aws",
                "instances": [{"id": "false-id", "skip_destroy": false}]
            }
        ]
    }))?;
    let parsed = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        parsed
            .resources()
            .iter()
            .map(|resource| (
                resource.address().as_str(),
                resource.id().map(String::as_str)
            ))
            .collect::<Vec<_>>(),
        vec![
            ("aws_item.skip_true", Some("true-id")),
            ("aws_item.skip_false", Some("false-id")),
        ]
    );

    for skip_destroy in [json!("true"), json!(0), json!([])] {
        let next_bytes = encode_state(json!({
            "mode": "managed", "type": "aws_item", "name": "invalid_skip_destroy",
            "provider": "hashicorp/aws",
            "instances": [{"id": "item-id", "skip_destroy": skip_destroy}],
        }))?;
        expect_error_after_success(&next_bytes, TfStateError::MalformedState)?;
    }
    Ok(())
}

#[test]
fn writer_legacy_opentofu_registry_aws_source_is_preserved() -> Result<(), String> {
    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_s3_bucket", "name": "legacy",
        "provider": "provider[\"registry.opentofu.org/-/aws\"]",
        "instances": [{"id": "legacy-aws-id"}],
    }))?;
    let expected = parse_tf_state(&bytes).map_err(|error| format!("{error:?}"))?;
    assert_state_identities(
        &expected,
        4,
        7,
        "L",
        &[(
            "aws_s3_bucket.legacy",
            "registry.opentofu.org/-/aws",
            "aws_s3_bucket",
            TfMode::Managed,
            None,
            Some("legacy-aws-id"),
            None,
        )],
    );
    let captured = TfCapturedState::parse(&bytes).map_err(|error| error.to_string())?;
    assert_eq!(captured.state(), &expected);
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Complete(captured)
    );
    Ok(())
}
