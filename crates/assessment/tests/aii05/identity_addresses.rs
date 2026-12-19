use super::*;

#[test]
fn escaped_module_keys_are_canonical_for_addresses_lookup_and_duplicates() -> Result<(), String> {
    let escaped = encode_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_item",
            "name": "bucket",
            "module": r#"module.app["\u0078"]"#,
            "provider": "hashicorp/aws",
            "instances": [{"id": "bucket-1"}],
        }],
    }))?;
    let captured = TfCapturedState::parse(&escaped).map_err(|error| error.to_string())?;
    assert_eq!(
        captured.state().resources()[0].address(),
        "module.app[\"x\"].aws_item.bucket"
    );
    assert!(matches!(
        captured.lookup_resource("module.app[\"x\"].aws_item.bucket"),
        TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some("bucket-1")
    ));
    let duplicate_spellings = encode_document(json!({
        "version": 4,
        "serial": 1,
        "lineage": "L",
        "resources": [
            {
                "mode": "managed", "type": "aws_item", "name": "bucket",
                "module": r#"module.app["x"]"#,
                "provider": "hashicorp/aws", "instances": [{"id": "bucket-1"}],
            },
            {
                "mode": "managed", "type": "aws_item", "name": "bucket",
                "module": r#"module.app["\u0078"]"#,
                "provider": "hashicorp/aws", "instances": [{"id": "bucket-2"}],
            },
        ],
    }))?;
    assert_eq!(
        parse_tf_state(&duplicate_spellings),
        Err(TfStateError::InvalidIdentity)
    );
    Ok(())
}

#[test]
fn module_indexes_reject_leading_zeroes() {
    let canonical = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"bucket","module":"module.net[0]","provider":"hashicorp/aws","instances":[{"id":"bucket-1"}]}]}"#;
    assert!(matches!(
        parse_tf_state(canonical),
        Ok(state) if state.resources()[0].address() == "module.net[0].aws_item.bucket"
    ));
    let leading_zero = br#"{"version":4,"serial":1,"lineage":"L","resources":[{"mode":"managed","type":"aws_item","name":"bucket","module":"module.net[00]","provider":"hashicorp/aws","instances":[{"id":"bucket-1"}]}]}"#;
    assert_eq!(
        parse_tf_state(leading_zero),
        Err(TfStateError::InvalidIdentity)
    );
}

#[test]
fn escaped_provider_key_uses_decoded_length_at_the_boundary() -> Result<(), String> {
    let escaped_boundary = format!("{}$${{", filled("a", 254));
    let provider =
        format!("provider[\"registry.terraform.io/hashicorp/aws\"].west[\"{escaped_boundary}\"]");
    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_item", "name": "bucket",
        "instances": [{"id": "bucket-1", "provider": provider}],
    }))?;
    let expected_provider =
        format!("registry.terraform.io/hashicorp/aws.west[\"{escaped_boundary}\"]");
    assert!(matches!(
        parse_tf_state(&bytes),
        Ok(state)
            if state.resources()[0].provider() == &expected_provider
                && state.resources()[0].id().map(String::as_str) == Some("bucket-1")
    ));
    let over_boundary = format!("{}$${{", filled("a", 255));
    let provider =
        format!("provider[\"registry.terraform.io/hashicorp/aws\"].west[\"{over_boundary}\"]");
    let bytes = encode_state(json!({
        "mode": "managed", "type": "aws_item", "name": "bucket",
        "instances": [{"id": "bucket-1", "provider": provider}],
    }))?;
    expect_error_after_success(&bytes, TfStateError::InvalidIdentity)
}

#[test]
fn instance_level_provider_config_keys_are_retained_for_lookup() {
    let captured = TfCapturedState::parse(
        br#"{
            "version": 4,
            "serial": 3,
            "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "aws_s3_bucket", "name": "regional",
                "instances": [
                    {"index_key":"west","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"west\"]","id":"bucket-west"},
                    {"index_key":"east","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].regional[\"east\"]","id":"bucket-east"}
                ]
            }]
        }"#,
    )
    .expect("instance-level provider state parses");
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.regional[\"west\"]"),
        TfResourceLookup::Managed(resource)
            if resource.provider() == "registry.opentofu.org/hashicorp/aws.regional[\"west\"]"
                && resource.id().map(String::as_str) == Some("bucket-west")
    ));
    assert!(matches!(
        captured.lookup_resource("aws_s3_bucket.regional[\"east\"]"),
        TfResourceLookup::Managed(resource)
            if resource.provider() == "registry.opentofu.org/hashicorp/aws.regional[\"east\"]"
                && resource.id().map(String::as_str) == Some("bucket-east")
    ));
}

#[test]
fn provider_aliases_preserve_registry_authority_and_short_inputs() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [
                {"mode":"managed","type":"aws_item","name":"primary","provider":"provider[\"registry.terraform.io/hashicorp/aws\"].west","instances":[{"id":"b-1"}]},
                {"mode":"data","type":"aws_item","name":"secondary","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"].east","instances":[{"id":"b-2"}]},
                {"mode":"managed","type":"aws_item","name":"plain","provider":"hashicorp/aws.west","instances":[{"id":"b-3"}]}
            ]
        }"#,
    );
    let state = parsed.expect("mixed provider sources parse");
    assert!(
        state
            .resources()
            .iter()
            .map(|resource| {
                (
                    resource.address().as_str(),
                    resource.provider().as_str(),
                    resource.mode(),
                )
            })
            .eq([
                (
                    "aws_item.primary",
                    "registry.terraform.io/hashicorp/aws.west",
                    TfMode::Managed
                ),
                (
                    "data.aws_item.secondary",
                    "registry.opentofu.org/hashicorp/aws.east",
                    TfMode::DataSource
                ),
                ("aws_item.plain", "hashicorp/aws.west", TfMode::Managed),
            ])
    );
}
