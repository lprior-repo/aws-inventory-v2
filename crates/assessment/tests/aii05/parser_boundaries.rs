use super::*;

#[test]
fn nested_indexed_modules_and_escaped_keys_derive_exact_addresses() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "b",
                "module": "module.net[0].module.app[\"blue\"]",
                "provider": "hashicorp/aws",
                "instances": [{"index_key": "a\"b\\c", "id": "b-1"}]
            }]
        }"#,
    );
    let parsed_parsed = parsed.expect("nested indexed resource parses");
    assert_eq!(parsed_parsed.version(), 4);
    assert_eq!(parsed_parsed.serial(), 1);
    assert_eq!(parsed_parsed.lineage(), "L");
    assert_eq!(parsed_parsed.resources().len(), 1);
    assert!(resource_identity_matches(
        &parsed_parsed.resources()[0],
        "module.net[0].module.app[\"blue\"].aws_s3_bucket.b[\"a\\\"b\\\\c\"]",
        "hashicorp/aws",
        "aws_s3_bucket",
        TfMode::Managed,
        Some(&TfInstanceKey::Key("a\"b\\c".to_owned())),
        Some("b-1"),
        None,
    ));
}

#[test]
fn unicode_hcl_identifiers_preserve_exact_addresses_and_lookup() {
    let bytes = r#"{
        "version": 4,
        "serial": 2,
        "lineage": "L",
        "resources": [{
            "mode": "managed",
            "type": "aws_桶-é",
            "name": "café-東京",
            "module": "module.Δelta_名",
            "provider": "hashicorp/aws",
            "instances": [{"id": "unicode-id"}]
        }]
    }"#
    .as_bytes();
    let parsed = parse_tf_state(bytes).expect("unicode state parses");
    assert_eq!(parsed.version(), 4);
    assert_eq!(parsed.serial(), 2);
    assert_eq!(parsed.lineage(), "L");
    assert_eq!(parsed.resources().len(), 1);
    assert!(resource_identity_matches(
        &parsed.resources()[0],
        "module.Δelta_名.aws_桶-é.café-東京",
        "hashicorp/aws",
        "aws_桶-é",
        TfMode::Managed,
        None,
        Some("unicode-id"),
        None,
    ));
    let captured = TfCapturedState::parse(bytes).expect("unicode state capture parses");
    assert!(matches!(
        captured.lookup_resource("module.Δelta_名.aws_桶-é.café-東京"),
        TfResourceLookup::Managed(resource)
            if resource_identity_matches(
                resource,
                "module.Δelta_名.aws_桶-é.café-東京",
                "hashicorp/aws",
                "aws_桶-é",
                TfMode::Managed,
                None,
                Some("unicode-id"),
                None,
            )
    ));
}

#[test]
fn invalid_unicode_hcl_identifier_forms_are_rejected() -> Result<(), String> {
    for (resource_type, name, module, provider) in [
        ("aws_bucket", "1bucket", "module.valid", "hashicorp/aws"),
        ("aws_bucket", "\u{301}name", "module.valid", "hashicorp/aws"),
        ("aws_bucket", "valid\nname", "module.valid", "hashicorp/aws"),
        ("aws_bucket", "valid", "module.1invalid", "hashicorp/aws"),
        (
            "aws_bucket",
            "valid",
            "module.valid",
            "hashicorp/\u{301}äws",
        ),
    ] {
        let bytes = encode_state(json!({
            "mode": "managed",
            "type": resource_type,
            "name": name,
            "module": module,
            "provider": provider,
            "instances": [{"id": "b-1"}]
        }))?;
        assert_eq!(parse_tf_state(&bytes), Err(TfStateError::InvalidIdentity));
    }
    Ok(())
}

#[test]
fn escaped_module_index_key_is_preserved_exactly() {
    let parsed = parse_tf_state(
        br#"{
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_s3_bucket",
                "name": "b",
                "module": "module.net[0].module.app[\"a\\\"b\\\\c\"]",
                "provider": "hashicorp/aws",
                "instances": [{"id": "b-1"}]
            }]
        }"#,
    );
    assert_eq!(
        parsed.map(|state| {
            state
                .resources()
                .first()
                .map(|resource| resource.address().to_owned())
        }),
        Ok(Some(
            "module.net[0].module.app[\"a\\\"b\\\\c\"].aws_s3_bucket.b".to_owned()
        ))
    );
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
fn string_instance_keys_round_trip_canonical_addresses_and_lookup() {
    let captured = TfCapturedState::parse(
        br#"{
            "version": 4,
            "serial": 5,
            "lineage": "L",
            "resources": [
                {"mode":"managed","type":"aws_item","name":"empty","provider":"hashicorp/aws","instances":[{"index_key":"","id":"empty-id"}]},
                {"mode":"managed","type":"aws_item","name":"dollar","provider":"hashicorp/aws","instances":[{"index_key":"${x}","id":"dollar-id"}]},
                {"mode":"managed","type":"aws_item","name":"percent","provider":"hashicorp/aws","instances":[{"index_key":"%{x}","id":"percent-id"}]},
                {"mode":"managed","type":"aws_item","name":"newline","provider":"hashicorp/aws","instances":[{"index_key":"line\nkey","id":"newline-id"}]},
                {"mode":"managed","type":"aws_item","name":"module_key","module":"module.child[\"line\\nkey\"]","provider":"hashicorp/aws","instances":[{"id":"module-id"}]}
            ]
        }"#,
    )
    .expect("valid HCL string instance keys parse");
    for (address, id) in [
        ("aws_item.empty[\"\"]", "empty-id"),
        ("aws_item.dollar[\"$${x}\"]", "dollar-id"),
        ("aws_item.percent[\"%%{x}\"]", "percent-id"),
        ("aws_item.newline[\"line\\nkey\"]", "newline-id"),
        (
            "module.child[\"line\\nkey\"].aws_item.module_key",
            "module-id",
        ),
    ] {
        assert!(matches!(
            captured.lookup_resource(address),
            TfResourceLookup::Managed(resource) if resource.id().map(String::as_str) == Some(id)
        ));
    }
}
