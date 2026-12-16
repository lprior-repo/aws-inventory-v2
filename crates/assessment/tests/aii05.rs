use inventory_assessment::iac::terraform_state::{
    TfInstanceKey, TfMode, TfResource, TfState, TfStateError, parse_tf_state,
};
use proptest::prelude::*;

const ACCEPTED: &[u8] = br#"{
    "version": 4,
    "terraform_version": "1.9.0",
    "serial": 7,
    "lineage": "L",
    "outputs": {
        "db_password": {"value": "super-secret-output", "sensitive": true}
    },
    "resources": [
        {
            "mode": "managed",
            "type": "aws_s3_bucket",
            "name": "b",
            "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
            "instances": [
                {
                    "index_key": 0,
                    "schema_version": 0,
                    "attributes": {
                        "id": "b-1",
                        "bucket": "b",
                        "secret_access_key": "super-secret-attribute"
                    },
                    "sensitive_attributes": [["secret_access_key"]]
                }
            ],
            "sensitive_values": {"secret_access_key": "super-secret-attribute"}
        }
    ]
}"#;

#[test]
fn parse_tf_state_retains_exact_managed_identity() {
    let state = parse_tf_state(ACCEPTED).expect("accepted state is valid");
    assert_eq!(
        state,
        TfState {
            version: 4,
            serial: 7,
            lineage: "L".to_owned(),
            resources: vec![TfResource {
                address: "aws_s3_bucket.b[0]".to_owned(),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_s3_bucket".to_owned(),
                mode: TfMode::Managed,
                instance_key: Some(TfInstanceKey::Index(0)),
                id: "b-1".to_owned(),
            }]
            .into_boxed_slice(),
        }
    );
}

#[test]
fn parse_tf_state_protects_sensitive_state_values_from_rendering() {
    let state = parse_tf_state(ACCEPTED).expect("accepted state is valid");
    let rendered = format!("{state:?}");
    assert!(!rendered.contains("super-secret-output"));
    assert!(!rendered.contains("super-secret-attribute"));
    assert!(!rendered.contains("secret_access_key"));
    assert!(!rendered.contains("sensitive_values"));
}

#[test]
fn repeated_accepted_state_preserves_observable_result() {
    let first = parse_tf_state(ACCEPTED);
    let second = parse_tf_state(ACCEPTED);
    assert_eq!(first, second);
    assert!(first.is_ok());
}

#[test]
fn adverse_version_and_malformed_json_after_success_have_no_partial_state() {
    let accepted = parse_tf_state(ACCEPTED);
    assert!(accepted.is_ok());
    let unsupported = br#"{"version":99,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"b-1"}]}]}"#;
    assert_eq!(
        parse_tf_state(unsupported).map(|state| state.resources.len()),
        Err(TfStateError::UnsupportedVersion(99))
    );
    assert_eq!(
        parse_tf_state(b"{\"version\":4,\"serial\":7,").map(|state| state.resources.len()),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(parse_tf_state(ACCEPTED), accepted);
}

#[test]
fn data_source_is_retained_as_data_and_never_managed() {
    let state = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 0,
            "lineage": "L",
            "resources": [
                {
                    "mode": "data",
                    "type": "aws_s3_bucket",
                    "name": "b",
                    "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"]",
                    "instances": [{"attributes": {"id": "b-1", "secret": "hidden"}}]
                },
                {
                    "mode": "data",
                    "type": "aws_s3_bucket",
                    "name": "b",
                    "provider": "hashicorp/aws",
                    "instances": [{"index_key": "lookup", "id": "b-2"}]
                }
            ]
        }"#,
    )
    .expect("data source state is valid");
    assert_eq!(state.resources.len(), 2);
    assert_eq!(state.resources[0].mode, TfMode::DataSource);
    assert_eq!(state.resources[0].address, "data.aws_s3_bucket.b");
    assert_eq!(state.resources[0].provider, "hashicorp/aws");
    assert_eq!(state.resources[0].instance_key, None);
    assert_eq!(state.resources[0].id, "b-1");
    assert_eq!(
        state.resources[1].address,
        "data.aws_s3_bucket.b[\"lookup\"]"
    );
    assert_eq!(
        state.resources[1].instance_key,
        Some(TfInstanceKey::Key("lookup".to_owned()))
    );
    assert!(state.resources.iter().all(|r| r.mode != TfMode::Managed));
    assert!(!format!("{state:?}").contains("hidden"));
}

#[test]
fn malformed_identity_boundaries_are_rejected_atomically() {
    let cases: &[(&[u8], TfStateError)] = &[
        (
            br#"{"version":4,"serial":7,"lineage":"","resources":[]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"unknown","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":""}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"bad\nid"}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"provider[\"registry.terraform.io/only\"]","instances":[{"id":"b-1"}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","address":"data.aws_s3_bucket.b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"},{"id":"b-2"}]}]}"#,
            TfStateError::InvalidIdentity,
        ),
        (
            br#"{"version":4,"serial":-1,"lineage":"L","resources":[]}"#,
            TfStateError::MalformedState,
        ),
        (
            br#"[]"#,
            TfStateError::MalformedState,
        ),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            parse_tf_state(bytes).map(|state| state.resources.len()),
            Err(expected.clone())
        );
    }
    assert_eq!(parse_tf_state(ACCEPTED).map(|state| state.serial), Ok(7));
}

proptest! {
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
        prop_assert_eq!(
            parsed,
            Ok(TfState {
                version: 4,
                serial: suffix,
                lineage: format!("lineage-{suffix}"),
                resources: vec![TfResource {
                    address: format!("{resource_type}.{name}[{index}]"),
                    provider: "hashicorp/aws".to_owned(),
                    resource_type: resource_type.clone(),
                    mode: TfMode::Managed,
                    instance_key: Some(TfInstanceKey::Index(index)),
                    id,
                }]
                .into_boxed_slice(),
            })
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
}
