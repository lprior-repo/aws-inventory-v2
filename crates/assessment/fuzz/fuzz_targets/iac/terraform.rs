use inventory_assessment::iac::terraform_coverage::{
    CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
};
use inventory_assessment::iac::terraform_state::{TfStateError, parse_tf_state};

mod oracles {
    use super::{
        CoverageFailure, StateFileEvidence, TerraformCoverage, TfStateError, classify_state_source,
        parse_tf_state,
    };
    use serde_json::Value;
    use std::sync::OnceLock;

    static CHECK: OnceLock<()> = OnceLock::new();

    type LateInstanceCase = (&'static str, &'static str, Option<TfStateError>);

    const LATE_SOURCES: [&str; 4] = [
        "registry.terraform.io/hashicorp/aws",
        "registry.opentofu.org/hashicorp/aws",
        "registry.example.org/hashicorp/aws",
        "hashicorp/aws",
    ];
    const OBJECT_IDENTITY: &str = r#", "identity":{"id":"not-a-physical-id","nested":[null,7]}"#;
    const LATE_CASES: [LateInstanceCase; 9] = [
        ("", OBJECT_IDENTITY, None),
        (
            r#"[\"east\"]"#,
            OBJECT_IDENTITY,
            Some(TfStateError::InvalidIdentity),
        ),
        ("[0]", OBJECT_IDENTITY, Some(TfStateError::InvalidIdentity)),
        ("", r#", "identity":42"#, Some(TfStateError::MalformedState)),
        (
            "",
            r#", "identity":true"#,
            Some(TfStateError::MalformedState),
        ),
        (
            "",
            r#", "identity":"id""#,
            Some(TfStateError::MalformedState),
        ),
        ("", r#", "identity":[]"#, Some(TfStateError::MalformedState)),
        ("", r#", "identity":null"#, None),
        ("", "", None),
    ];

    pub(super) fn check() {
        CHECK.get_or_init(|| {
            check_registry_providers();
            check_provider_choice_grammar();
            check_mutated_public_admission();
            check_mutated_deposed_and_outputs();
            check_reader_keys_and_surrogates();
            for source in LATE_SOURCES {
                for (case, serial) in LATE_CASES.iter().zip(7..=15) {
                    assert_late_instance(source, case, serial);
                }
            }
        });
    }

    pub(super) fn check_generated_late_instance(data: &[u8]) {
        if let [source, case, serial] = data {
            assert_late_instance(
                LATE_SOURCES[usize::from(*source) % LATE_SOURCES.len()],
                &LATE_CASES[usize::from(*case) % LATE_CASES.len()],
                u64::from(*serial),
            );
        }
    }

    fn assert_late_instance(source: &str, case: &LateInstanceCase, serial: u64) {
        let (provider_key, identity_field, expected_error) = case;
        let state = format!(
            concat!(
                r#"{{"version":4,"serial":{0},"lineage":"late-instance-oracle","resources":["#,
                r#"{{"mode":"managed","type":"aws_bucket","name":"b","instances":["#,
                r#"{{"index_key":0,"id":"first","provider":"provider[\"{1}\"]"}},"#,
                r#"{{"index_key":1,"provider":"provider[\"{1}\"]{2}"{3}}}]}}]}}"#,
            ),
            serial, source, provider_key, identity_field,
        );
        let coverage = classify_state_source(StateFileEvidence::Readable(state.as_bytes()));
        match (expected_error, coverage) {
            (None, TerraformCoverage::Complete(capture)) => {
                let state = capture.state();
                assert_eq!(state.version(), 4);
                assert_eq!(state.serial(), serial);
                assert_eq!(state.lineage(), "late-instance-oracle");
                let [first, late] = state.resources() else {
                    panic!("expected two retained instances");
                };
                assert_eq!(first.address(), "aws_bucket.b[0]");
                assert_eq!(first.provider(), source);
                assert_eq!(first.id().map(String::as_str), Some("first"));
                assert_eq!(late.address(), "aws_bucket.b[1]");
                assert_eq!(late.provider(), source);
                assert!(late.id().is_none());
            }
            (Some(expected), TerraformCoverage::Failed(CoverageFailure::InvalidState(actual))) => {
                assert_eq!(&actual, expected, "{source}{provider_key}{identity_field}");
            }
            (expected, actual) => panic!(
                "{source}{provider_key}{identity_field}: expected {expected:?}, got {actual:?}"
            ),
        }
    }

    fn check_registry_providers() {
        let fixtures: &[(&[u8], &[u8], &str, &str)] = &[
            (
                br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.terraform.io/hashicorp/aws\"].east","instances":[{"id":"b-1"}]}]}"#,
                br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].east","instances":[{"id":"b-1"}]}]}"#,
                "registry.terraform.io/hashicorp/aws.east",
                "registry.opentofu.org/hashicorp/aws.east",
            ),
            (
                br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.terraform.io/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#,
                br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].west","instances":[{"id":"b-1"}]}]}"#,
                "registry.terraform.io/hashicorp/aws.west",
                "registry.opentofu.org/hashicorp/aws.west",
            ),
        ];
        for (terraform, opentofu, expected_terraform, expected_opentofu) in fixtures {
            let terraform = classify_state_source(StateFileEvidence::Readable(terraform));
            let opentofu = classify_state_source(StateFileEvidence::Readable(opentofu));
            let terraform_provider = first_provider(&terraform);
            let opentofu_provider = first_provider(&opentofu);
            assert_eq!(terraform_provider, Some(*expected_terraform));
            assert_eq!(opentofu_provider, Some(*expected_opentofu));
            assert_ne!(terraform_provider, opentofu_provider);
        }
    }

    fn first_provider<'a>(coverage: &'a TerraformCoverage) -> Option<&'a str> {
        match coverage {
            TerraformCoverage::Complete(capture) => capture
                .state()
                .resources()
                .first()
                .map(|resource| resource.provider().as_str()),
            _ => None,
        }
    }

    fn check_provider_choice_grammar() {
        let sources = [
            "registry.terraform.io/hashicorp/aws",
            "registry.opentofu.org/hashicorp/aws",
        ];
        let aliases = ["east", "west"];
        let keys = ["primary", "secondary"];
        check_resource_provider_choices(&sources, &aliases, &keys);
        check_instance_only_provider_choices(&sources, &aliases, &keys);
    }

    fn check_resource_provider_choices(sources: &[&str], aliases: &[&str], keys: &[&str]) {
        for resource_source in sources {
            for resource_alias in aliases {
                let resource_provider = format!("provider[\"{resource_source}\"].{resource_alias}");
                let expected = format!("{resource_source}.{resource_alias}");
                assert_generated_provider_choice(Some(&resource_provider), None, Some(&expected));
                check_instance_provider_overrides(
                    &resource_provider,
                    resource_source,
                    resource_alias,
                    sources,
                    aliases,
                    keys,
                );
                check_misplaced_resource_keys(&resource_provider, keys);
            }
        }
    }

    fn check_instance_provider_overrides(
        resource_provider: &str,
        resource_source: &str,
        resource_alias: &str,
        sources: &[&str],
        aliases: &[&str],
        keys: &[&str],
    ) {
        for instance_source in sources {
            for instance_alias in aliases {
                let instance_provider = format!("provider[\"{instance_source}\"].{instance_alias}");
                let matches =
                    resource_source == *instance_source && resource_alias == *instance_alias;
                let expected = matches.then(|| format!("{instance_source}.{instance_alias}"));
                assert_generated_provider_choice(
                    Some(resource_provider),
                    Some(&instance_provider),
                    expected.as_deref(),
                );
                check_keyed_instance_overrides(
                    resource_provider,
                    &instance_provider,
                    instance_source,
                    instance_alias,
                    matches,
                    keys,
                );
            }
        }
    }

    fn check_keyed_instance_overrides(
        resource_provider: &str,
        instance_provider: &str,
        source: &str,
        alias: &str,
        matches: bool,
        keys: &[&str],
    ) {
        for key in keys {
            let keyed_provider = format!("{instance_provider}[\"{key}\"]");
            let expected = matches.then(|| format!("{source}.{alias}[\"{key}\"]"));
            assert_generated_provider_choice(
                Some(resource_provider),
                Some(&keyed_provider),
                expected.as_deref(),
            );
        }
    }

    fn check_misplaced_resource_keys(resource_provider: &str, keys: &[&str]) {
        for key in keys {
            let misplaced_key = format!("{resource_provider}[\"{key}\"]");
            assert_generated_provider_choice(Some(&misplaced_key), None, None);
        }
    }

    fn check_instance_only_provider_choices(sources: &[&str], aliases: &[&str], keys: &[&str]) {
        for source in sources {
            for alias in aliases {
                let provider = format!("provider[\"{source}\"].{alias}");
                let expected = format!("{source}.{alias}");
                assert_generated_provider_choice(None, Some(&provider), Some(&expected));
                check_instance_only_keyed_choices(&provider, source, alias, keys);
            }
        }
    }

    fn check_instance_only_keyed_choices(provider: &str, source: &str, alias: &str, keys: &[&str]) {
        for key in keys {
            let keyed_provider = format!("{provider}[\"{key}\"]");
            let expected = format!("{source}.{alias}[\"{key}\"]");
            assert_generated_provider_choice(None, Some(&keyed_provider), Some(&expected));
        }
    }

    fn assert_generated_provider_choice(
        resource_provider: Option<&str>,
        instance_provider: Option<&str>,
        expected_provider: Option<&str>,
    ) {
        let mut resource = serde_json::json!({
            "mode": "managed",
            "type": "aws_bucket",
            "name": "generated",
            "instances": [{"index_key": 0, "id": "bucket-id"}]
        });
        if let Some(provider) = resource_provider {
            resource["provider"] = Value::String(provider.to_owned());
        }
        if let Some(provider) = instance_provider {
            resource["instances"][0]["provider"] = Value::String(provider.to_owned());
        }
        let bytes = serde_json::to_vec(&serde_json::json!({
            "version": 4,
            "serial": 7,
            "lineage": "provider-choice-oracle",
            "resources": [resource]
        }))
        .expect("generated provider state encoding");

        let parsed = parse_tf_state(&bytes);
        let coverage = classify_state_source(StateFileEvidence::Readable(&bytes));
        match expected_provider {
            Some(expected_provider) => {
                let parsed = parsed.expect("generated valid provider state");
                let [resource] = parsed.resources() else {
                    panic!("generated provider state resource count");
                };
                assert_eq!(resource.provider(), expected_provider);
                match coverage {
                    TerraformCoverage::Complete(capture) => {
                        assert_eq!(capture.state(), &parsed);
                    }
                    _ => panic!("generated valid provider state coverage"),
                }
            }
            None => {
                assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
                assert_eq!(
                    coverage,
                    TerraformCoverage::Failed(CoverageFailure::InvalidState(
                        TfStateError::InvalidIdentity
                    ))
                );
            }
        }
    }

    fn check_mutated_public_admission() {
        let mut document: Value = serde_json::from_slice(
            br#"{"version":4,"serial":7,"lineage":"admission","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"direct-id","attributes":{"id":"direct-id"}},{"index_key":1,"attributes_flat":{"id":"legacy-id"}}]}]}"#,
        )
        .expect("admission fixture JSON");
        let accepted_bytes = serde_json::to_vec(&document).expect("admission fixture encoding");
        let accepted = classify_state_source(StateFileEvidence::Readable(&accepted_bytes));
        assert!(matches!(
            &accepted,
            TerraformCoverage::Complete(capture)
                if capture.state().lineage() == "admission"
                    && capture.state().resources().len() == 2
                    && capture.state().resources()[0].id().map(String::as_str) == Some("direct-id")
                    && capture.state().resources()[1].id().map(String::as_str) == Some("legacy-id")
        ));

        document["resources"][0]["instances"][0]["id"] = Value::String(" ".to_owned());
        let mutated_direct = serde_json::to_vec(&document).expect("mutated direct id encoding");
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&mutated_direct)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
            accepted
        );

        document["resources"][0]["instances"][0]["id"] = Value::String("direct-id".to_owned());
        document["resources"][0]["instances"][1]["attributes_flat"]["id"] =
            Value::String(" \t ".to_owned());
        let mutated_legacy = serde_json::to_vec(&document).expect("mutated legacy id encoding");
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(&mutated_legacy)),
            TerraformCoverage::Complete(capture)
                if capture.state().resources().len() == 2
                    && capture.state().resources()[0].id().map(String::as_str) == Some("direct-id")
                    && capture.state().resources()[1].id().is_none()
        ));

        document["resources"][0]["instances"][1]["attributes_flat"]["id"] =
            Value::String("legacy-id".to_owned());
        document["resources"][0]["provider"] =
            Value::String(r#"provider["registry.opentofu.org/hashicorp/aws"]"#.to_owned());
        let mutated_provider =
            serde_json::to_vec(&document).expect("mutated provider source encoding");
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(&mutated_provider)),
            TerraformCoverage::Complete(capture)
                if capture.state().resources().len() == 2
                    && capture.state().resources().iter().all(|resource|
                        resource.provider() == "registry.opentofu.org/hashicorp/aws")
        ));

        document["resources"][0]["provider"] = Value::String("hashicorp/".to_owned());
        let invalid_provider =
            serde_json::to_vec(&document).expect("invalid provider source encoding");
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&invalid_provider)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
        );
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(&mutated_provider)),
            TerraformCoverage::Complete(capture)
                if capture.state().resources().iter().all(|resource|
                    resource.provider() == "registry.opentofu.org/hashicorp/aws")
        ));
    }

    fn check_mutated_deposed_and_outputs() {
        let mut document: Value = serde_json::from_slice(
            br#"{"version":4,"serial":7,"lineage":"mutation-oracle","outputs":{"flag":{"value":true,"type":"string"}},"resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"current"},{"index_key":0,"deposed":"zzzzzzzz","id":"old"}]}]}"#,
        )
        .expect("deposed and cty fixture JSON");
        let accepted_bytes = serde_json::to_vec(&document).expect("accepted fixture encoding");
        let accepted = classify_state_source(StateFileEvidence::Readable(&accepted_bytes));
        let TerraformCoverage::Complete(capture) = &accepted else {
            panic!("opaque deposed key and cty bool-to-string output should be accepted");
        };
        assert_eq!(capture.state().version(), 4);
        assert_eq!(capture.state().serial(), 7);
        assert_eq!(capture.state().lineage(), "mutation-oracle");
        assert_eq!(capture.state().resources().len(), 2);
        assert_eq!(
            capture.state().resources()[0].id().map(String::as_str),
            Some("current")
        );
        assert_eq!(capture.state().resources()[0].deposed(), None);
        assert_eq!(
            capture.state().resources()[1].id().map(String::as_str),
            Some("old")
        );
        assert_eq!(
            capture.state().resources()[1]
                .deposed()
                .map(|key| key.as_str()),
            Some("zzzzzzzz")
        );
        assert_eq!(
            parse_tf_state(&accepted_bytes).as_ref(),
            Ok(capture.state())
        );

        document["resources"][0]["instances"][1]["deposed"] = Value::String("1234567".to_owned());
        let short_deposed = serde_json::to_vec(&document).expect("short deposed encoding");
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&short_deposed)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
            accepted
        );

        document["resources"][0]["instances"][1]["deposed"] = Value::String("zzzzzzzz".to_owned());
        document["outputs"]["flag"]["value"] = serde_json::json!({"unexpected": true});
        let wrong_output = serde_json::to_vec(&document).expect("wrong output encoding");
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&wrong_output)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&accepted_bytes)),
            accepted
        );
    }

    fn check_reader_keys_and_surrogates() {
        let escaped_key = br#"{"\u0076ersion":4,"serial":7,"lineage":"L","resources":[]}"#;
        let escaped_value: Value = serde_json::from_slice(escaped_key).expect("oracle JSON");
        assert_eq!(
            escaped_value.get("version").and_then(Value::as_u64),
            Some(4)
        );
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(escaped_key)),
            TerraformCoverage::Complete(capture)
                if capture.state().version() == 4
                    && capture.state().serial() == 7
                    && capture.state().lineage() == "L"
                    && capture.state().resources().is_empty()
        ));

        let literal_key: String = serde_json::from_slice(br#""version""#).expect("oracle key");
        let escaped_key: String = serde_json::from_slice(br#""\u0076ersion""#).expect("oracle key");
        assert_eq!(literal_key, escaped_key);
        let duplicate_escaped_key =
            br#"{"version":4,"\u0076ersion":5,"serial":7,"lineage":"L","resources":[]}"#;
        let duplicate_value: Value =
            serde_json::from_slice(duplicate_escaped_key).expect("oracle JSON");
        assert_eq!(
            duplicate_value.get("version").and_then(Value::as_u64),
            Some(5)
        );
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(duplicate_escaped_key)),
            TerraformCoverage::Failed(_)
        ));

        let malformed_surrogate = br#"{"version":4,"serial":7,"lineage":"\uD800","resources":[]}"#;
        assert!(serde_json::from_slice::<Value>(malformed_surrogate).is_err());
        assert!(matches!(
            classify_state_source(StateFileEvidence::Readable(malformed_surrogate)),
            TerraformCoverage::Failed(_)
        ));
    }
}

pub(super) fn check(data: &[u8]) {
    oracles::check();
    oracles::check_generated_late_instance(data);
    let classified = classify_state_source(StateFileEvidence::Readable(data));
    let parsed = parse_tf_state(data);
    assert!(!matches!(classified, TerraformCoverage::Unobserved(_)));
    if let TerraformCoverage::Complete(capture) = classified {
        assert_eq!(parsed.as_ref().ok(), Some(capture.state()));
    } else {
        assert!(parsed.is_err());
    }
}
