#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::iac::cloudformation_resources::{TemplateError, parse_template};
use proptest::prelude::*;
use serde_json::{Value, json};

fn template_with_resource(
    logical_id: &str,
    resource_type: &str,
    physical_id: Option<&str>,
) -> String {
    let mut declaration = serde_json::Map::new();
    declaration.insert("Type".to_owned(), Value::String(resource_type.to_owned()));
    if let Some(present_physical_id) = physical_id {
        declaration.insert(
            "PhysicalResourceId".to_owned(),
            Value::String(present_physical_id.to_owned()),
        );
    }
    let mut resources = serde_json::Map::new();
    resources.insert(logical_id.to_owned(), Value::Object(declaration));
    json!({"Resources": resources}).to_string()
}

fn declaration_fields(
    template: &[u8],
) -> Result<Vec<(String, String, Option<String>)>, TemplateError> {
    parse_template(template).map(|items| {
        items
            .into_vec()
            .into_iter()
            .map(|item| {
                (
                    item.logical_id.as_str().to_owned(),
                    item.resource_type.as_str().to_owned(),
                    item.physical_id.map(|value| value.as_str().to_owned()),
                )
            })
            .collect()
    })
}

#[test]
fn parse_template_preserves_logical_type_and_optional_physical_identity() {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"bucket-1","Properties":{}},"Role":{"Type":"AWS::IAM::Role"}}}"#;
    let expected = Ok(vec![
        (
            "Bucket".to_owned(),
            "AWS::S3::Bucket".to_owned(),
            Some("bucket-1".to_owned()),
        ),
        ("Role".to_owned(), "AWS::IAM::Role".to_owned(), None),
    ]);
    assert_eq!(declaration_fields(template), expected);
    assert_eq!(declaration_fields(template), expected);
}

#[test]
fn parse_template_accepts_empty_resources_map() {
    assert_eq!(
        parse_template(br#"{"Resources":{}}"#).map(|items| items.is_empty()),
        Ok(true)
    );
}

#[test]
fn parse_template_accepts_lowercase_logical_ids_and_provider_types() {
    let template = br#"{"Resources":{"bucket":{"Type":"aws::s3::Bucket"},"vendor":{"Type":"thirdparty::service::Resource"},"custom":{"Type":"Custom::Widget"}}}"#;
    assert_eq!(
        declaration_fields(template),
        Ok(vec![
            ("bucket".to_owned(), "aws::s3::Bucket".to_owned(), None,),
            (
                "vendor".to_owned(),
                "thirdparty::service::Resource".to_owned(),
                None,
            ),
            ("custom".to_owned(), "Custom::Widget".to_owned(), None),
        ])
    );
}

#[test]
fn parse_template_rejects_malformed_json_after_success_without_partial_result() {
    let valid = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
    assert_eq!(parse_template(valid).map(|items| items.len()), Ok(1));
    assert_eq!(
        parse_template(br#"{"Resources":{"Bucket":{"Type":7}}}"#),
        Err(TemplateError::InvalidResourceType)
    );
    assert_eq!(parse_template(b"{"), Err(TemplateError::MalformedJson));
}

#[test]
fn parse_template_rejects_invalid_resources_container_and_physical_id() {
    assert_eq!(
        parse_template(br#"{}"#),
        Err(TemplateError::MissingOrInvalidResources)
    );
    assert_eq!(
        parse_template(
            br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":8}}}"#
        ),
        Err(TemplateError::InvalidPhysicalId)
    );
}

#[test]
fn parse_template_rejects_non_object_root_and_invalid_resources_container() {
    assert_eq!(parse_template(br#"[]"#), Err(TemplateError::NotObject));
    assert_eq!(
        parse_template(br#"{"Resources":[]}"#),
        Err(TemplateError::MissingOrInvalidResources)
    );
    assert_eq!(
        parse_template(br#"{"Resources":null}"#),
        Err(TemplateError::MissingOrInvalidResources)
    );
}

#[test]
fn parse_template_rejects_invalid_logical_ids_and_resource_declarations() {
    for logical_id in ["1Bucket", "Bad-Name", "Bad Name", ""] {
        let template = template_with_resource(logical_id, "AWS::S3::Bucket", None);
        assert_eq!(
            parse_template(template.as_bytes()),
            Err(TemplateError::InvalidLogicalId)
        );
    }
    assert_eq!(
        parse_template(br#"{"Resources":{"Bucket":7}}"#),
        Err(TemplateError::InvalidResourceDeclaration)
    );
}

#[test]
fn parse_template_rejects_missing_and_malformed_resource_types() {
    assert_eq!(
        parse_template(br#"{"Resources":{"Bucket":{}}}"#),
        Err(TemplateError::InvalidResourceType)
    );
    for resource_type in [
        "AWS:S3:Bucket",
        "AWS::",
        "::Bucket",
        "AWS:::Bucket",
        "AWS::S3::",
    ] {
        let template = template_with_resource("Bucket", resource_type, None);
        assert_eq!(
            parse_template(template.as_bytes()),
            Err(TemplateError::InvalidResourceType)
        );
    }
}

#[test]
fn parse_template_rejects_control_characters_in_physical_ids() {
    assert_eq!(
        parse_template(
            br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"bad\u0001id"}}}"#
        ),
        Err(TemplateError::InvalidPhysicalId)
    );
}

#[test]
fn parse_template_enforces_logical_id_and_resource_type_length_boundaries() {
    let mut maximum_logical_id = String::from("A");
    while maximum_logical_id.len() < 255 {
        maximum_logical_id.push('a');
    }
    let template = template_with_resource(&maximum_logical_id, "AWS::S3::Bucket", None);
    assert_eq!(
        parse_template(template.as_bytes()).map(|items| items.len()),
        Ok(1)
    );
    maximum_logical_id.push('a');
    let next_template = template_with_resource(&maximum_logical_id, "AWS::S3::Bucket", None);
    assert_eq!(
        parse_template(next_template.as_bytes()),
        Err(TemplateError::InvalidLogicalId)
    );

    let mut maximum_namespace = String::from("A");
    while maximum_namespace.len() < 253 {
        maximum_namespace.push('A');
    }
    let maximum_type = format!("{maximum_namespace}::A");
    let parsed_template = template_with_resource("Bucket", &maximum_type, None);
    assert_eq!(
        parse_template(parsed_template.as_bytes()).map(|items| items.len()),
        Ok(1)
    );
    let overlong_type = format!("{maximum_namespace}::AA");
    let resource_template = template_with_resource("Bucket", &overlong_type, None);
    assert_eq!(
        parse_template(resource_template.as_bytes()),
        Err(TemplateError::InvalidResourceType)
    );
}

#[test]
fn parse_template_enforces_physical_id_length_boundaries() {
    let mut maximum_physical_id = String::from("x");
    while maximum_physical_id.len() < 1024 {
        maximum_physical_id.push('x');
    }
    let template = template_with_resource("Bucket", "AWS::S3::Bucket", Some(&maximum_physical_id));
    assert_eq!(
        parse_template(template.as_bytes()).map(|items| items.len()),
        Ok(1)
    );
    maximum_physical_id.push('x');
    let next_template =
        template_with_resource("Bucket", "AWS::S3::Bucket", Some(&maximum_physical_id));
    assert_eq!(
        parse_template(next_template.as_bytes()),
        Err(TemplateError::InvalidPhysicalId)
    );
}

proptest! {
    #[test]
    fn declarations_preserve_generated_logical_and_resource_type(
        logical_id in "[A-Za-z][A-Za-z0-9]{0,20}",
        namespace in "[A-Za-z][A-Za-z0-9]{0,10}",
        resource in "[A-Za-z][A-Za-z0-9]{0,10}"
    ) {
        let resource_type = format!("{namespace}::{resource}");
        let mut resources = serde_json::Map::new();
        resources.insert(logical_id.clone(), json!({"Type": &resource_type}));
        let template = json!({"Resources": resources});
        let parsed = parse_template(template.to_string().as_bytes());
        let fields = parsed.map(|values| {
            values
                .into_vec()
                .into_iter()
                .map(|item| {
                    (
                        item.logical_id.as_str().to_owned(),
                        item.resource_type.as_str().to_owned(),
                        item.physical_id.map(|value| value.as_str().to_owned()),
                    )
                })
                .collect::<Vec<_>>()
        });
        prop_assert_eq!(
            fields,
            Ok(vec![(logical_id, resource_type, None)])
        );
    }
}
