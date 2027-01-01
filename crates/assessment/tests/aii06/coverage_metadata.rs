use super::*;

fn numeric_output_state(token: &str) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": 71,
        "lineage": "lineage-cty-binary-exponent",
        "outputs": {"binary": {"value": token, "type": "number"}},
        "resources": []
    })
    .to_string()
    .into_bytes()
}

#[test]
fn cty_binary_exponents_adjacent_to_the_range_are_classified_by_the_public_parser() {
    for token in [
        "15p2147483642",
        "15p2147483643",
        "15p+2147483643",
        "-15p2147483643",
        "15p-2147483649",
        "15p-2147483650",
        "-15p-2147483650",
        "15p-2147483651",
        "-15p-2147483651",
        "15p-2147483652",
        "8p-2147483652",
    ] {
        let bytes = numeric_output_state(token);
        let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
        assert!(
            matches!(
                coverage,
                TerraformCoverage::Complete(state)
                    if state.state().serial() == 71
                        && state.state().lineage() == "lineage-cty-binary-exponent"
                        && state.state().resources().is_empty()
            ),
            "valid CTY binary exponent {token:?} must be accepted"
        );
    }
}

#[test]
fn out_of_range_cty_binary_exponents_are_rejected_without_other_invalid_metadata() {
    for token in [
        "15p2147483644",
        "15p-2147483653",
        "-15p-2147483653",
        "7p-2147483652",
    ] {
        let bytes = numeric_output_state(token);
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState)),
            "out-of-range CTY binary exponent {token:?} must fail parsing"
        );
    }
}

#[test]
fn invalid_attributes_and_outputs_fail_without_exposing_state_output_values() {
    let mut valid: Value =
        serde_json::from_slice(&valid_state(5, "lineage-fields", "attribute-bucket"))
            .expect("fixture must be valid JSON");
    valid["outputs"] = json!({
        "bucket_name": {"value": "private-output-value", "type": "string", "sensitive": true},
        "bucket_count": {"value": 1, "type": "number"}
    });
    let valid_bytes = valid.to_string().into_bytes();
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid_bytes));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(state)
            if state.state().lineage() == "lineage-fields" && state.state().serial() == 5
    ));
    assert!(!format!("{accepted:?}").contains("private-output-value"));
    assert_eq!(
        accepted,
        TerraformCoverage::Complete(
            TfCapturedState::parse(&valid_bytes).expect("valid fixture parses")
        )
    );

    for malformed in [
        {
            let mut state = valid.clone();
            state["resources"][0]["instances"][0]["id"] = json!("direct-id");
            state["resources"][0]["instances"][0]["attributes"] = json!([]);
            state
        },
        {
            let mut state = valid.clone();
            state["outputs"] = json!({"bucket_name": {"value": "untyped", "sensitive": true}});
            state
        },
        {
            let mut state = valid.clone();
            state["outputs"] = json!([]);
            state
        },
    ] {
        let bytes = malformed.to_string().into_bytes();
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&valid_bytes)),
            accepted
        );
    }

    let duplicate_outputs = br#"{"version":4,"serial":5,"lineage":"lineage-fields","outputs":{"same":{"value":"one","type":"string","sensitive":false},"same":{"value":"two","type":"string","sensitive":false}},"resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets","provider":"hashicorp/aws","instances":[{"id":"direct-id","attributes":[]}]}]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(duplicate_outputs)),
        TerraformCoverage::Failed(CoverageFailure::AmbiguousState)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&valid_bytes)),
        accepted
    );
}

#[test]
fn terraform_v4_check_result_wire_values_are_valid_state_evidence() {
    let bytes = json!({
        "version": 4,
        "serial": 1,
        "lineage": "lineage-check-results",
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
            }
        ]
    })
    .to_string()
    .into_bytes();
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(&bytes))
    else {
        panic!("Terraform v4 check result values must not invalidate state coverage");
    };
    assert_eq!(state.state().version(), 4);
    assert_eq!(state.state().serial(), 1);
    assert_eq!(state.state().lineage(), "lineage-check-results");
    assert!(state.state().resources().is_empty());
}

#[test]
fn typed_sensitive_paths_and_nested_check_results_fail_closed_without_leaking_values() {
    let mut valid = json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": 11,
        "lineage": "lineage-typed-metadata",
        "resources": [resource("assets", "public-bucket-id")],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": "aws_s3_bucket.assets",
            "status": "pass",
            "instances": [{
                "address": "aws_s3_bucket.assets[0]",
                "status": "pass"
            }]
        }]
    });
    valid["resources"][0]["instances"][0]["attributes"] = json!({
        "id": "public-bucket-id",
        "items": [{"secret": "sensitive-number-index-value"}],
        "objects": {"blue": {"secret": "sensitive-string-index-value"}}
    });
    valid["resources"][0]["instances"][0]["sensitive_attributes"] = json!([
        [
            {"type": "get_attr", "value": "items"},
            {"type": "index", "value": {"type": "number", "value": 0}},
            {"type": "get_attr", "value": "secret"}
        ],
        [
            {"type": "get_attr", "value": "objects"},
            {"type": "index", "value": {"type": "string", "value": "blue"}},
            {"type": "get_attr", "value": "secret"}
        ]
    ]);
    let valid_bytes = valid.to_string().into_bytes();
    let accepted = classify_state_source(StateFileEvidence::Readable(&valid_bytes));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(state)
            if state.state().version() == 4
                && state.state().serial() == 11
                && state.state().lineage() == "lineage-typed-metadata"
                && state.state().resources().len() == 1
                && state.state().resources()[0].address() == "aws_s3_bucket.assets[0]"
                && state.state().resources()[0].id().map(String::as_str) == Some("public-bucket-id")
    ));
    for sensitive in [
        "sensitive-number-index-value",
        "sensitive-string-index-value",
    ] {
        assert!(!format!("{accepted:?}").contains(sensitive));
    }

    let mut malformed_cases = Vec::new();
    let mut malformed = valid.clone();
    malformed["terraform_version"] = json!(false);
    malformed_cases.push(malformed);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"] = json!({});
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"] = json!("not-an-array");
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"] = json!([42]);
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"] = json!([{"object_kind": "resource"}]);
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"][0]["instances"] = json!([{}]);
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["check_results"][0]["instances"][0]["address"] = json!(42);
    malformed_cases.push(malformed_copy);

    for invalid in [
        json!(null),
        json!({"object_addr":"aws_s3_bucket.assets[0]"}),
        json!({"object_addr":" ", "status":"pass"}),
        json!({"object_addr":"aws_s3_bucket.assets[0]", "status":"fail", "failure_messages":[null]}),
    ] {
        let mut malformed_copy = valid.clone();
        malformed_copy["check_results"][0]["objects"] = json!([invalid]);
        malformed_cases.push(malformed_copy);
    }

    let mut malformed_copy = valid.clone();
    malformed_copy["resources"][0]["instances"][0]["sensitive_attributes"][0][1]["value"] =
        json!({"type": "number", "value": "not-a-number"});
    malformed_cases.push(malformed_copy);

    let mut malformed_copy = valid.clone();
    malformed_copy["resources"][0]["instances"][0]["sensitive_attributes"][1][1]["value"] =
        json!({"type": "bool", "value": "true"});
    malformed_cases.push(malformed_copy);

    for current_malformed in malformed_cases {
        let bytes = current_malformed.to_string().into_bytes();
        let rejected = classify_state_source(StateFileEvidence::Readable(&bytes));
        assert_eq!(
            rejected,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        for sensitive in [
            "sensitive-number-index-value",
            "sensitive-string-index-value",
        ] {
            assert!(!format!("{rejected:?}").contains(sensitive));
        }
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&valid_bytes)),
            accepted
        );
    }
}

#[test]
fn terraform_version_and_check_addresses_are_validated_across_replay() {
    let accepted = json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": 21,
        "lineage": "lineage-version-and-check-address",
        "resources": [resource("assets", "bucket-valid")],
        "check_results": [{
            "object_kind": "resource",
            "config_addr": "aws_s3_bucket.assets",
            "status": "pass",
            "instances": [{
                "address": "aws_s3_bucket.assets[0]",
                "status": "pass"
            }]
        }]
    });
    let accepted_bytes = accepted.to_string().into_bytes();
    let expected = TerraformCoverage::Complete(
        TfCapturedState::parse(&accepted_bytes).expect("valid version and addresses parse"),
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
        expected
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
        expected
    );

    for malformed in [
        {
            let mut state = accepted.clone();
            state["terraform_version"] = json!("garbage");
            state
        },
        {
            let mut state = accepted.clone();
            state["terraform_version"] = json!("1.10.0garbage");
            state
        },
        {
            let mut state = accepted.clone();
            state["check_results"][0]["config_addr"] = json!("aws_s3_bucket.assets[0]");
            state
        },
        {
            let mut state = accepted.clone();
            state["check_results"][0]["config_addr"] = json!("[");
            state
        },
    ] {
        let bytes = malformed.to_string().into_bytes();
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
            expected
        );
    }
}
