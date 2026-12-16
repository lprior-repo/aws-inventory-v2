use inventory_assessment::iac::cloudformation_resources::{
    CfnDeclaration, LogicalId, PhysicalId, ResourceType, TemplateError, parse_template,
};
use proptest::prelude::*;
use serde_json::json;

#[test]
fn parse_template_preserves_logical_type_and_optional_physical_identity() {
    let template = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"bucket-1","Properties":{}},"Role":{"Type":"AWS::IAM::Role"}}}"#;
    let parsed = parse_template(template);
    assert_eq!(
        parsed,
        Ok(vec![
            CfnDeclaration {
                logical_id: LogicalId::parse("Bucket").expect("literal logical ID is valid"),
                resource_type: ResourceType::parse("AWS::S3::Bucket")
                    .expect("literal resource type is valid"),
                physical_id: Some(
                    PhysicalId::parse("bucket-1").expect("literal physical ID is valid")
                ),
            },
            CfnDeclaration {
                logical_id: LogicalId::parse("Role").expect("literal logical ID is valid"),
                resource_type: ResourceType::parse("AWS::IAM::Role")
                    .expect("literal resource type is valid"),
                physical_id: None,
            },
        ]
        .into_boxed_slice())
    );
    assert_eq!(parse_template(template), parsed);
}

#[test]
fn parse_template_accepts_empty_resources_map() {
    assert_eq!(
        parse_template(br#"{"Resources":{}}"#).map(|items| items.is_empty()),
        Ok(true)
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

proptest! {
    #[test]
    fn declarations_preserve_generated_logical_and_resource_type(
        logical_id in "[A-Z][A-Za-z0-9]{0,20}",
        resource_type in "[A-Z][A-Za-z0-9:]{0,30}"
    ) {
        let mut resources = serde_json::Map::new();
        resources.insert(logical_id.clone(), json!({"Type": &resource_type}));
        let template = json!({"Resources": resources});
        let parsed = parse_template(template.to_string().as_bytes());
        prop_assert_eq!(parsed.map(|values| values.into_vec()), Ok(vec![CfnDeclaration {
            logical_id: LogicalId::parse(&logical_id).expect("generated logical ID is valid"),
            resource_type: ResourceType::parse(&resource_type).expect("generated resource type is valid"),
            physical_id: None,
        }]));
    }
}
