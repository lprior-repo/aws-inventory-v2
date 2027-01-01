use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_managed_instances_derive_provider_address_and_type(
        name in "[a-z][a-z0-9_]{0,20}",
        resource_type in "[a-z][a-z0-9_]{0,20}",
        suffix in 0_u64..100,
        index in 0_u64..20,
    ) {
        let id = format!("{name}-{suffix}");
        let state_json = format!(
            r#"{{"version":4,"serial":{suffix},"lineage":"lineage-{suffix}","resources":[{{"mode":"managed","type":"{resource_type}","name":"{name}","provider":"hashicorp/aws","instances":[{{"index_key":{index},"id":"{id}"}}]}}]}}"#
        );
        let parsed = parse_tf_state(state_json.as_bytes());
        let parsed_parsed = parsed.expect("generated managed instance parses");
        prop_assert_eq!(parsed_parsed.version(), 4);
        prop_assert_eq!(parsed_parsed.serial(), suffix);
        prop_assert_eq!(parsed_parsed.lineage(), &format!("lineage-{suffix}"));
        prop_assert_eq!(parsed_parsed.resources().len(), 1);
        let address = format!("{resource_type}.{name}[{index}]");
        prop_assert!(resource_identity_matches(
            &parsed_parsed.resources()[0],
            &address,
            "hashicorp/aws",
            &resource_type,
            TfMode::Managed,
            Some(&TfInstanceKey::Index(index)),
            Some(id.as_str()),
            None,
        ));
    }

    #[test]
    fn generated_negative_index_keys_never_return_state(index in -1000_i64..0) {
        let state_json = format!(
            r#"{{"version":4,"serial":0,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{{"index_key":{index},"id":"b-1"}}]}}]}}"#
        );
        prop_assert_eq!(
            parse_tf_state(state_json.as_bytes()),
            Err(TfStateError::InvalidIdentity)
        );
    }

    #[test]
    fn generated_unsupported_versions_never_return_state(version in 0_u64..1000) {
        prop_assume!(version != 4);
        let state_json = format!(
            r#"{{"version":{version},"serial":0,"lineage":"L","resources":[]}}"#
        );
        prop_assert_eq!(
            parse_tf_state(state_json.as_bytes()),
            Err(TfStateError::UnsupportedVersion(version))
        );
    }

    #[test]
    fn generated_explicit_null_ids_are_rejected_with_or_without_full_redaction(
        name in "[a-z][a-z0-9_]{0,20}",
        serial in 0_u64..1000,
        fully_sensitive in any::<bool>(),
    ) {
        let mut instance = json!({"id": null});
        if fully_sensitive {
            instance["sensitive_attributes"] = json!([[]]);
        }
        let document = json!({
            "version": 4,
            "serial": serial,
            "lineage": format!("lineage-{serial}"),
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": name,
                "provider": "hashicorp/aws",
                "instances": [instance],
            }],
        });
        let state_json = serde_json::to_vec(&document).expect("test fixture serializes");
        prop_assert_eq!(
            parse_tf_state(&state_json),
            Err(TfStateError::MalformedState)
        );
        prop_assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&state_json)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
    }

    #[test]
    fn generated_unusable_provider_ids_are_absent_in_both_attribute_encodings(
        overlong in any::<bool>(),
        length in 1025_usize..1033,
        flat in any::<bool>(),
    ) {
        let provider_id = if overlong { filled("x", length) } else { " \t ".to_owned() };
        let attributes = json!({"id": provider_id});
        let instance = if flat {
            json!({"attributes_flat": attributes})
        } else {
            json!({"attributes": attributes})
        };
        let document = json!({
            "version": 4,
            "serial": 7,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "provider_id",
                "provider": "hashicorp/aws",
                "instances": [instance],
            }],
        });
        let state_json = serde_json::to_vec(&document).expect("test fixture serializes");
        let parsed = parse_tf_state(&state_json).expect("provider ID without a usable value parses");
        prop_assert_eq!(parsed.version(), 4);
        prop_assert_eq!(parsed.serial(), 7);
        prop_assert_eq!(parsed.lineage(), "L");
        prop_assert_eq!(parsed.resources().len(), 1);
        prop_assert!(resource_identity_matches(
            &parsed.resources()[0],
            "aws_s3_bucket.provider_id",
            "hashicorp/aws",
            "aws_s3_bucket",
            TfMode::Managed,
            None,
            None,
            None,
        ));
        let coverage = classify_state_source(StateFileEvidence::Readable(&state_json));
        prop_assert!(matches!(
            &coverage,
            TerraformCoverage::Complete(capture)
                if capture.state().version() == 4
                    && capture.state().serial() == 7
                    && capture.state().lineage() == "L"
                    && capture.state().resources().len() == 1
                    && resource_identity_matches(
                        &capture.state().resources()[0],
                        "aws_s3_bucket.provider_id",
                        "hashicorp/aws",
                        "aws_s3_bucket",
                        TfMode::Managed,
                        None,
                        None,
                        None,
                    )
                    && matches!(
                        capture.lookup_resource("aws_s3_bucket.provider_id"),
                        TfResourceLookup::Managed(resource) if resource.id().is_none()
                    )
        ));

        prop_assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&state_json)),
            coverage
        );
    }
}
