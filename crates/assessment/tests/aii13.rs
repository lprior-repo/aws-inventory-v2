use std::collections::BTreeMap;

use inventory_assessment::iac::declared_config::{
    ConfiguredValue, DeclaredConfigError, DeclaredProperty, DeclaredValue, RawProperty, RawValue,
    UnknownReason, normalize_declared_property, parse_declared_value,
};
use proptest::prelude::*;

#[test]
fn iac_i13_preserves_known_scalar_after_unsupported_input() -> Result<(), Box<dyn std::error::Error>>
{
    let accepted = normalize_declared_property(
        " AWS::S3::Bucket ",
        " Versioning . Status ",
        RawProperty::Present(RawValue::String(String::from("Enabled"))),
    )?;
    assert_eq!(
        accepted,
        DeclaredProperty {
            resource_type: String::from("AWS::S3::Bucket"),
            property_path: vec![String::from("Versioning"), String::from("Status")]
                .into_boxed_slice(),
            value: ConfiguredValue::Known(DeclaredValue::String(String::from("Enabled"))),
        }
    );

    let mut intrinsic = BTreeMap::new();
    intrinsic.insert(
        String::from("Fn::Sub"),
        RawValue::String(String::from("${BucketName}")),
    );
    let rejected = parse_declared_value(
        "AWS::S3::Bucket",
        "Versioning.Status",
        RawProperty::Present(RawValue::Object(intrinsic)),
    );
    assert_eq!(
        rejected,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    assert_eq!(
        accepted.value,
        ConfiguredValue::Known(DeclaredValue::String(String::from("Enabled")))
    );
    Ok(())
}

#[test]
fn iac_i13_distinguishes_absent_from_explicit_null() {
    let absent = parse_declared_value("AWS::S3::Bucket", "Versioning.Status", RawProperty::Absent);
    let explicit_null = parse_declared_value(
        "AWS::S3::Bucket",
        "Versioning.Status",
        RawProperty::Present(RawValue::Null),
    );
    assert_eq!(absent, ConfiguredValue::Absent);
    assert_eq!(explicit_null, ConfiguredValue::ExplicitNull);
    assert_ne!(absent, explicit_null);
}

#[test]
fn iac_i13_preserves_nested_values_and_redacts_sensitive_payloads()
-> Result<(), Box<dyn std::error::Error>> {
    let mut nested = BTreeMap::new();
    nested.insert(
        String::from("Owner"),
        RawValue::Sensitive(Box::new(RawValue::String(String::from("private-owner")))),
    );
    nested.insert(String::from("Public"), RawValue::Boolean(true));
    let parsed = normalize_declared_property(
        "AWS::S3::Bucket",
        "Tags",
        RawProperty::Present(RawValue::Object(nested)),
    )?;
    let ConfiguredValue::Known(DeclaredValue::Object(fields)) = parsed.value else {
        return Err("nested object was not retained as a known value".into());
    };
    assert_eq!(
        fields.get("Public"),
        Some(&ConfiguredValue::Known(DeclaredValue::Boolean(true)))
    );
    assert!(matches!(
        fields.get("Owner"),
        Some(ConfiguredValue::Known(DeclaredValue::Sensitive(_)))
    ));
    assert!(!format!("{fields:?}").contains("private-owner"));
    Ok(())
}

#[test]
fn iac_i13_turns_excessively_nested_input_into_unknown() {
    let nested = (0..9).fold(RawValue::Boolean(true), |value, _| {
        RawValue::Array(vec![value].into_boxed_slice())
    });
    assert_eq!(
        parse_declared_value("AWS::S3::Bucket", "Tags", RawProperty::Present(nested),),
        ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
    );
}

#[test]
fn iac_i13_rejects_invalid_declaration_paths() {
    assert_eq!(
        normalize_declared_property("  ", "Name", RawProperty::Absent),
        Err(DeclaredConfigError::EmptyResourceType)
    );
    assert_eq!(
        normalize_declared_property("AWS::S3::Bucket", "Tags..Owner", RawProperty::Absent),
        Err(DeclaredConfigError::InvalidPropertyPath)
    );
}

proptest! {
    #[test]
    fn iac_i13_retains_every_supported_scalar_string(value in "[A-Za-z0-9_-]{0,32}") {
        let result = parse_declared_value(
            "AWS::S3::Bucket",
            "Versioning.Status",
            RawProperty::Present(RawValue::String(value.clone())),
        );
        prop_assert_eq!(
            result,
            ConfiguredValue::Known(DeclaredValue::String(value)),
        );
    }
}
