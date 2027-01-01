use super::*;

#[test]
fn sensitive_id_or_root_keeps_complete_resource_but_suppresses_id() {
    for (sensitive_path, secret_id, lineage) in [
        (
            json!([{"type": "get_attr", "value": "id"}]),
            "SI_SECRET_RESOURCE_ID_6E2069B4",
            "lineage-sensitive-id",
        ),
        (
            json!([]),
            "SI_SECRET_ROOT_ID_7A1F5C3D",
            "lineage-sensitive-root",
        ),
    ] {
        let mut fixture = json!({
            "version": 4,
            "terraform_version": "1.10.0",
            "serial": 23,
            "lineage": lineage,
            "resources": [resource("assets", secret_id)]
        });
        fixture["resources"][0]["instances"][0]["sensitive_attributes"] = json!([sensitive_path]);
        let bytes = fixture.to_string().into_bytes();
        let expected_state = TfCapturedState::parse(&bytes)
            .expect("sensitive values do not make readable state incomplete");
        assert_eq!(expected_state.state().version(), 4);
        assert_eq!(expected_state.state().serial(), 23);
        assert_eq!(expected_state.state().lineage(), lineage);
        let [resource] = expected_state.state().resources() else {
            panic!("expected one retained resource identity");
        };
        assert_resource_identity(
            resource,
            "aws_s3_bucket.assets[0]",
            "registry.terraform.io/hashicorp/aws",
            "aws_s3_bucket",
            TfMode::Managed,
            Some(&TfInstanceKey::Index(0)),
            None,
            None,
        );
        assert!(matches!(
            expected_state.lookup_resource("aws_s3_bucket.assets[0]"),
            inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(managed_resource)
                if managed_resource.id().is_none()
        ));
        assert!(!format!("{expected_state:?}").contains(secret_id));

        let complete = TerraformCoverage::Complete(expected_state);
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            complete
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&bytes)),
            complete
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(b"{")),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        let recovered_bytes =
            valid_state(24, "lineage-sensitive-recovery", "public-id-after-recovery");
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&recovered_bytes)),
            TerraformCoverage::Complete(
                TfCapturedState::parse(&recovered_bytes).expect("recovery state is valid")
            )
        );
    }
}

#[test]
fn sensitive_direct_and_nested_ids_must_agree_without_leaking_or_stale_recovery() {
    let direct_secret = "SI_SECRET_DIRECT_ID_9B7E31D4";
    let nested_secret = "SI_SECRET_NESTED_ID_4C2A8F60";
    let sensitive_path = json!([[{"type": "get_attr", "value": "id"}]]);
    let mut conflicting = json!({
        "version": 4,
        "serial": 23,
        "lineage": "lineage-sensitive-conflict",
        "resources": [resource("assets", nested_secret)]
    });
    conflicting["resources"][0]["instances"][0]["id"] = json!(direct_secret);
    conflicting["resources"][0]["instances"][0]["sensitive_attributes"] = sensitive_path.clone();
    let conflicting_bytes = conflicting.to_string().into_bytes();
    let rejected = classify_state_source(StateFileEvidence::Readable(&conflicting_bytes));
    assert_eq!(
        rejected,
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
    assert!(!format!("{rejected:?}").contains(direct_secret));
    assert!(!format!("{rejected:?}").contains(nested_secret));

    let shared_secret = "SI_SECRET_SHARED_ID_71D3A8C5";
    let mut matching = json!({
        "version": 4,
        "serial": 24,
        "lineage": "lineage-sensitive-matching",
        "resources": [resource("assets", shared_secret)]
    });
    matching["resources"][0]["instances"][0]["id"] = json!(shared_secret);
    matching["resources"][0]["instances"][0]["sensitive_attributes"] = sensitive_path;
    let matching_bytes = matching.to_string().into_bytes();
    let accepted = classify_state_source(StateFileEvidence::Readable(&matching_bytes));
    assert!(matches!(
        &accepted,
        TerraformCoverage::Complete(state)
            if state.state().serial() == 24
                && state.state().lineage() == "lineage-sensitive-matching"
                && state.state().resources().len() == 1
                && state.state().resources()[0].address() == "aws_s3_bucket.assets[0]"
                && state.state().resources()[0].id().is_none()
    ));
    assert!(!format!("{accepted:?}").contains(shared_secret));

    let mut malformed_cases = Vec::new();
    let mut malformed = matching.clone();
    malformed["resources"][0]["instances"][0]["id"] = json!(42);
    malformed_cases.push(malformed);
    let mut malformed_copy = matching.clone();
    malformed_copy["resources"][0]["instances"][0]["id"] = Value::Null;
    malformed_cases.push(malformed_copy);
    let mut malformed_copy = matching.clone();
    malformed_copy["resources"][0]["instances"][0]["attributes"] = json!([]);
    malformed_cases.push(malformed_copy);
    let mut malformed_copy = matching.clone();
    malformed_copy["resources"][0]["instances"][0]["sensitive_attributes"] = json!(42);
    malformed_cases.push(malformed_copy);
    let mut malformed_copy = matching.clone();
    malformed_copy["resources"][0]["instances"][0]["sensitive_attributes"] =
        json!([[{"type": "get_attr", "value": 42}]]);
    malformed_cases.push(malformed_copy);

    for (index, current_malformed) in malformed_cases.into_iter().enumerate() {
        let malformed_bytes = current_malformed.to_string().into_bytes();
        let next_rejected = classify_state_source(StateFileEvidence::Readable(&malformed_bytes));
        assert_eq!(
            next_rejected,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        for secret in [shared_secret, direct_secret, nested_secret] {
            assert!(!format!("{next_rejected:?}").contains(secret));
        }
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(&matching_bytes)),
            accepted
        );

        let recovery_serial = 25 + index as u64;
        let recovery_lineage = format!("lineage-sensitive-recovery-{index}");
        let recovery_id = format!("public-id-after-sensitive-recovery-{index}");
        let recovered = valid_state(recovery_serial, &recovery_lineage, &recovery_id);
        assert_exact_single_resource_state(
            &classify_state_source(StateFileEvidence::Readable(&recovered)),
            recovery_serial,
            &recovery_lineage,
            "assets",
            &recovery_id,
        );
    }
}

#[test]
fn mixed_managed_and_data_resources_accept_typed_bool_set_keys() {
    let mut fixture = json!({
        "version": 4,
        "terraform_version": "1.10.0",
        "serial": 25,
        "lineage": "lineage-mixed-bool-set-key",
        "resources": [
            resource("assets", "managed-bucket-id"),
            {
                "mode": "data",
                "type": "aws_s3_bucket",
                "name": "discovered",
                "provider": "registry.terraform.io/hashicorp/aws",
                "instances": [{
                    "index_key": "west",
                    "attributes": {"id": "SI_SECRET_DATA_ID_96A4C712", "flags": [true]},
                    "sensitive_attributes": [
                        [{"type": "get_attr", "value": "id"}],
                        [
                            {"type": "get_attr", "value": "flags"},
                            {"type": "index", "value": {"type": "bool", "value": true}}
                        ]
                    ]
                }]
            }
        ]
    });
    let bytes = fixture.to_string().into_bytes();
    let expected = TerraformCoverage::Complete(
        TfCapturedState::parse(&bytes).expect("typed cty bool key and mixed resources parse"),
    );
    let TerraformCoverage::Complete(state) = &expected else {
        unreachable!();
    };
    assert_eq!(state.state().version(), 4);
    assert_eq!(state.state().serial(), 25);
    assert_eq!(state.state().lineage(), "lineage-mixed-bool-set-key");
    let resources = state.state().resources();
    assert_eq!(resources.len(), 2);
    assert_resource_identity(
        &resources[0],
        "aws_s3_bucket.assets[0]",
        "registry.terraform.io/hashicorp/aws",
        "aws_s3_bucket",
        TfMode::Managed,
        Some(&TfInstanceKey::Index(0)),
        Some("managed-bucket-id"),
        None,
    );
    assert_resource_identity(
        &resources[1],
        "data.aws_s3_bucket.discovered[\"west\"]",
        "registry.terraform.io/hashicorp/aws",
        "aws_s3_bucket",
        TfMode::DataSource,
        Some(&TfInstanceKey::Key("west".to_owned())),
        None,
        None,
    );
    assert!(matches!(
        state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("managed-bucket-id")
    ));
    assert!(matches!(
        state.lookup_resource("data.aws_s3_bucket.discovered[\"west\"]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::DataSource(resource)
            if resource.id().is_none()
    ));
    assert!(!format!("{expected:?}").contains("SI_SECRET_DATA_ID_96A4C712"));
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        expected
    );

    fixture["resources"][1]["instances"][0]["sensitive_attributes"][1][1]["value"] = json!(true);
    let bare_bool_bytes = fixture.to_string().into_bytes();
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bare_bool_bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        expected
    );
}

#[test]
fn modern_attributes_supersede_stale_flat_identity_but_not_flat_validation() {
    let mut state = json!({
        "version": 4, "serial": 5, "lineage": "mixed-attributes",
        "resources": [{
            "mode": "managed", "type": "aws_s3_bucket", "name": "mixed",
            "provider": "hashicorp/aws",
            "instances": [
                {"index_key": 0, "attributes": {"name": "b"}, "attributes_flat": {"id": "old"}},
                {"index_key": 1, "attributes": {"id": "new"}, "attributes_flat": {"id": "old"}},
                {"index_key": 2, "attributes_flat": {"id": "legacy"}}
            ]
        }]
    });
    let valid = state.to_string();
    let classify = |bytes| classify_state_source(StateFileEvidence::Readable(bytes));
    let TerraformCoverage::Complete(snapshot) = classify(valid.as_bytes()) else {
        panic!("mixed state should prefer modern attributes");
    };
    let [absent, modern, legacy] = snapshot.state().resources() else {
        panic!("expected three instances");
    };
    assert_eq!(absent.id(), None);
    assert_eq!(modern.id().map(String::as_str), Some("new"));
    assert_eq!(legacy.id().map(String::as_str), Some("legacy"));
    state["resources"][0]["instances"][1]["attributes_flat"]["id"] = json!(42);
    let invalid = state.to_string();
    assert_eq!(
        classify(invalid.as_bytes()),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
    assert_eq!(
        classify(valid.as_bytes()),
        TerraformCoverage::Complete(snapshot)
    );
}

#[test]
fn registry_authority_and_optional_ids_survive_coverage_replay_and_lookup() {
    let bytes = br#"{
        "version":4,"serial":3,"lineage":"lineage-authority-and-id",
        "resources":[
            {"mode":"managed","type":"aws_s3_bucket","name":"terraform",
             "provider":"provider[\"registry.terraform.io/hashicorp/aws\"].west",
             "instances":[{"attributes":{"id":""}}]},
            {"mode":"managed","type":"aws_s3_bucket","name":"opentofu",
             "provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].west",
             "instances":[{"attributes_flat":{"id":""}}]},
            {"mode":"managed","type":"aws_s3_bucket","name":"short",
             "provider":"hashicorp/aws.west",
             "instances":[{"attributes":{"id":"short-id"}}]}
        ]
    }"#;
    let accepted = classify_state_source(StateFileEvidence::Readable(bytes));
    let TerraformCoverage::Complete(state) = &accepted else {
        panic!("valid provider identities and optional nested IDs must be retained");
    };
    let resources = state.state().resources();
    assert_eq!(resources.len(), 3);
    for (resource, address, provider, id) in [
        (
            &resources[0],
            "aws_s3_bucket.terraform",
            "registry.terraform.io/hashicorp/aws.west",
            None,
        ),
        (
            &resources[1],
            "aws_s3_bucket.opentofu",
            "registry.opentofu.org/hashicorp/aws.west",
            None,
        ),
        (
            &resources[2],
            "aws_s3_bucket.short",
            "hashicorp/aws.west",
            Some("short-id"),
        ),
    ] {
        assert_resource_identity(
            resource,
            address,
            provider,
            "aws_s3_bucket",
            TfMode::Managed,
            None,
            id,
            None,
        );
    }
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        accepted
    );
    for (address, provider, id) in [
        (
            "aws_s3_bucket.terraform",
            "registry.terraform.io/hashicorp/aws.west",
            None,
        ),
        (
            "aws_s3_bucket.opentofu",
            "registry.opentofu.org/hashicorp/aws.west",
            None,
        ),
        (
            "aws_s3_bucket.short",
            "hashicorp/aws.west",
            Some("short-id"),
        ),
    ] {
        assert!(matches!(
            state.lookup_resource(address),
            inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
                if resource.provider() == provider && resource.id().map(String::as_str) == id
        ));
    }

    let direct_empty_id = br#"{"version":4,"serial":3,"lineage":"lineage-authority-and-id","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"direct","provider":"hashicorp/aws","instances":[{"id":""}]}]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(direct_empty_id)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        accepted
    );
}

#[test]
fn provider_defined_non_string_ids_do_not_invalidate_coverage() {
    let bytes = br#"{
        "version":4,"serial":1,"lineage":"lineage-optional-id",
        "resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets",
        "provider":"hashicorp/aws","instances":[
            {"index_key":0,"attributes":{"id":42,"name":"assets"}}
        ]}]
    }"#;
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(bytes))
    else {
        panic!("provider-defined non-string IDs do not invalidate resource coverage");
    };
    let [resource] = state.state().resources() else {
        panic!("expected one state resource");
    };
    assert_eq!(resource.address(), "aws_s3_bucket.assets[0]");
    assert_eq!(resource.id(), None);
    assert!(matches!(
        state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(found)
            if found.id().is_none()
    ));

    let malformed_explicit_id = br#"{"version":4,"serial":1,"lineage":"lineage-optional-id","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets","provider":"hashicorp/aws","instances":[{"id":42}]}]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(malformed_explicit_id)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
}

#[test]
fn deposed_instances_without_provider_ids_remain_evidence_but_not_current() {
    let bytes = br#"{
        "version":4,"serial":1,"lineage":"lineage-deposed-no-id",
        "resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets",
        "provider":"hashicorp/aws","instances":[
            {"index_key":0,"deposed":"deadbeef","attributes":{"id":null}}
        ]}]
    }"#;
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(bytes))
    else {
        panic!("valid deposed identity without an import ID remains complete");
    };
    assert_eq!(state.state().resources().len(), 1);
    assert_eq!(state.state().resources()[0].id(), None);
    assert_eq!(
        state.state().resources()[0]
            .deposed()
            .map(|key| key.as_str()),
        Some("deadbeef")
    );
    assert!(matches!(
        state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Absent
    ));
}

#[test]
fn deposed_instances_are_preserved_but_never_returned_as_current() {
    let bytes = br#"{
        "version":4,"serial":1,"lineage":"lineage-deposed",
        "resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets",
        "provider":"hashicorp/aws","instances":[
            {"index_key":0,"id":"current-bucket"},
            {"index_key":0,"id":"retired-bucket","deposed":"deadbeef"}
        ]}]
    }"#;
    let TerraformCoverage::Complete(state) =
        classify_state_source(StateFileEvidence::Readable(bytes))
    else {
        panic!("current and deposed instances must be retained");
    };
    assert_eq!(state.state().resources().len(), 2);
    assert_eq!(state.state().resources()[0].deposed(), None);
    assert_eq!(
        state.state().resources()[1]
            .deposed()
            .map(|key| key.as_str()),
        Some("deadbeef")
    );
    assert!(matches!(
        state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Managed(resource)
            if resource.id().map(String::as_str) == Some("current-bucket") && resource.deposed().is_none()
    ));

    let only_deposed = br#"{
        "version":4,"serial":1,"lineage":"lineage-deposed-only",
        "resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets",
        "provider":"hashicorp/aws","instances":[
            {"index_key":0,"id":"retired-bucket","deposed":"deadbeef"}
        ]}]
    }"#;
    let TerraformCoverage::Complete(complete_state) =
        classify_state_source(StateFileEvidence::Readable(only_deposed))
    else {
        panic!("deposed-only state remains valid evidence");
    };
    assert!(matches!(
        complete_state.lookup_resource("aws_s3_bucket.assets[0]"),
        inventory_assessment::iac::terraform_state::TfResourceLookup::Absent
    ));
}
