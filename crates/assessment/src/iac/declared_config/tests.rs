use super::{
    ConfiguredValue, MAX_VALUE_BYTES, RawProperty, RawValue, UnknownReason, parse_declared_value,
    parse_declared_value_with_budget,
};

#[test]
fn present_root_values_respect_the_shared_node_budget() {
    use RawProperty::{Absent, Present};
    use UnknownReason::{NestingLimitExceeded, UnsupportedExpression, ValueLimitExceeded};

    let mut remaining = 3;
    for (raw, expected) in [
        (Absent, ConfiguredValue::Absent),
        (Present(RawValue::null()), ConfiguredValue::ExplicitNull),
        (
            Present(RawValue::unsupported_expression()),
            ConfiguredValue::Unknown(UnsupportedExpression),
        ),
        (
            Present(RawValue::unresolved_expression(NestingLimitExceeded)),
            ConfiguredValue::Unknown(NestingLimitExceeded),
        ),
        (
            Present(RawValue::null()),
            ConfiguredValue::Unknown(ValueLimitExceeded),
        ),
        (
            Present(RawValue::unsupported_expression()),
            ConfiguredValue::Unknown(ValueLimitExceeded),
        ),
        (Absent, ConfiguredValue::Absent),
    ] {
        assert_eq!(
            parse_declared_value_with_budget("AWS::S3::Bucket", "Value", raw, &mut remaining),
            expected
        );
    }
}

#[test]
fn terraform_expression_classification_preserves_framing_and_escapes() {
    use UnknownReason::{InvalidDeclaration, UnsupportedExpression, ValueLimitExceeded};

    let classify = |text: &str| {
        parse_declared_value(
            "aws_instance",
            "ami",
            RawProperty::Present(RawValue::from_terraform_expression(text)),
        )
    };
    for (text, reason) in [
        (r#"${"quoted \" text"}"#, UnsupportedExpression),
        ("${é}", UnsupportedExpression),
        ("${1 /* { */ + 1}", UnsupportedExpression),
        (r#"${/* " */ var.x}"#, UnsupportedExpression),
        ("${var.x # } \"\r\n}", UnsupportedExpression),
        ("%{ if var.ok // } \"\n }%{ endif }", UnsupportedExpression),
        (r#"${"/* # // }"}"#, UnsupportedExpression),
        ("${/* } */}", InvalidDeclaration),
        ("${var.x /* }", InvalidDeclaration),
        ("${var.x // }", InvalidDeclaration),
        ("$${literal}%%{literal}", InvalidDeclaration),
        ("${var.ok}%{ \t }", InvalidDeclaration),
        ("${{ key = true }", InvalidDeclaration),
        (r#"${"unterminated }"#, InvalidDeclaration),
    ] {
        assert_eq!(classify(text), ConfiguredValue::Unknown(reason), "{text:?}");
    }

    let mut text = String::with_capacity(MAX_VALUE_BYTES.saturating_add(1));
    text.push_str("${é");
    let padding = MAX_VALUE_BYTES.saturating_sub(text.len().saturating_add(1));
    text.extend(std::iter::repeat_n('x', padding));
    text.push('}');
    assert_eq!(
        classify(&text),
        ConfiguredValue::Unknown(UnsupportedExpression)
    );
    text.push('x');
    assert_eq!(
        classify(&text),
        ConfiguredValue::Unknown(ValueLimitExceeded)
    );
}

#[test]
fn array_constructors_agree_on_the_first_failing_prefix() {
    use UnknownReason::{InvalidDeclaration, ValueLimitExceeded};

    for (malformed_at, reason) in [(0, InvalidDeclaration), (4095, ValueLimitExceeded)] {
        let values = || {
            (0..4096).map(move |index| {
                if index == malformed_at {
                    RawValue::from_terraform_expression("${")
                } else {
                    RawValue::null()
                }
            })
        };
        let boxed = RawValue::array(values().collect::<Vec<_>>().into_boxed_slice());
        let streamed = RawValue::array_from_iter(values());
        let expected = ConfiguredValue::Unknown(reason);
        for raw in [boxed, streamed] {
            assert_eq!(
                parse_declared_value("AWS::S3::Bucket", "Values", RawProperty::Present(raw)),
                expected
            );
        }
    }
}

#[test]
fn source_specific_resource_type_validation_preserves_format_parity() {
    use super::{
        DeclaredConfigError, DeclaredConfigSource, normalize_declared_configuration_for_source,
    };
    use std::collections::BTreeMap;

    for (source, resource_type) in [
        (DeclaredConfigSource::CloudFormation, "AWS::S3::Bucket"),
        (DeclaredConfigSource::Cdk, "AWS::S3::Bucket"),
        (DeclaredConfigSource::Terraform, "aws_instance"),
        (DeclaredConfigSource::OpenTofu, "aws_instance"),
        (DeclaredConfigSource::Pulumi, "aws:s3/bucket:Bucket"),
        (DeclaredConfigSource::Pulumi, "aws::BucketObject"),
        (DeclaredConfigSource::Pulumi, "Group"),
        (DeclaredConfigSource::Pulumi, "Custom::Foo--Bar"),
        (DeclaredConfigSource::Pulumi, "1local_component"),
        (DeclaredConfigSource::Pulumi, "Custom::Foo.Bar"),
    ] {
        assert!(
            normalize_declared_configuration_for_source(source, resource_type, BTreeMap::new())
                .is_ok(),
            "{source:?}: {resource_type}"
        );
    }

    let mut properties = BTreeMap::new();
    properties.insert(String::from("enabled"), RawValue::boolean(true));
    properties.insert(String::from("nothing"), RawValue::null());
    properties.insert(
        String::from("computed"),
        RawValue::terraform_expression("${var.value}"),
    );
    let configuration = normalize_declared_configuration_for_source(
        DeclaredConfigSource::Pulumi,
        "1local_component",
        properties,
    );
    assert!(matches!(
        configuration,
        Ok(resolved_configuration)
            if resolved_configuration.resource_type() == "1local_component"
                && matches!(
                    resolved_configuration.property("enabled"),
                    Ok(super::DeclaredPropertyValue::Known(
                        super::DeclaredValue::Boolean(true)
                    ))
                )
                && matches!(
                    resolved_configuration.property("nothing"),
                    Ok(super::DeclaredPropertyValue::ExplicitNull)
                )
                && matches!(
                    resolved_configuration.property("computed"),
                    Ok(super::DeclaredPropertyValue::Unknown(
                        UnknownReason::UnsupportedExpression
                    ))
                )
                && matches!(
                    resolved_configuration.property("omitted"),
                    Ok(super::DeclaredPropertyValue::Absent)
                )
    ));
    for expected in [
        ConfiguredValue::Known(super::DeclaredValue::Boolean(true)),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
        ConfiguredValue::Known(super::DeclaredValue::Boolean(true)),
    ] {
        let raw = match &expected {
            ConfiguredValue::Unknown(_) => RawValue::terraform_expression("${var.value}"),
            ConfiguredValue::Absent | ConfiguredValue::ExplicitNull | ConfiguredValue::Known(_) => {
                RawValue::boolean(true)
            }
        };
        assert_eq!(
            super::parse_declared_value_for_source(
                DeclaredConfigSource::Pulumi,
                "1local_component",
                "enabled",
                RawProperty::Present(raw),
            ),
            expected
        );
    }
    assert_eq!(
        super::parse_declared_value_for_source(
            DeclaredConfigSource::Pulumi,
            "Custom::Foo.Bar",
            "enabled",
            RawProperty::Present(RawValue::boolean(true)),
        ),
        ConfiguredValue::Known(super::DeclaredValue::Boolean(true))
    );
    assert_eq!(
        super::parse_declared_value_for_source(
            DeclaredConfigSource::CloudFormation,
            "Custom::Foo.Bar",
            "enabled",
            RawProperty::Present(RawValue::boolean(true)),
        ),
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );

    for (source, resource_type) in [
        (DeclaredConfigSource::CloudFormation, "Custom::Foo.Bar"),
        (DeclaredConfigSource::CloudFormation, "Bucket"),
        (DeclaredConfigSource::Pulumi, "Custom::123"),
        (DeclaredConfigSource::Pulumi, "Group:Child"),
        (DeclaredConfigSource::Terraform, "AWS::S3::Bucket"),
        (DeclaredConfigSource::OpenTofu, "AWS::S3::Bucket"),
        (DeclaredConfigSource::Pulumi, "1aws:s3/bucket:Bucket"),
        (DeclaredConfigSource::Pulumi, "aws:1module:Bucket"),
        (DeclaredConfigSource::Pulumi, "aws::1Bucket"),
    ] {
        assert_eq!(
            normalize_declared_configuration_for_source(source, resource_type, BTreeMap::new()),
            Err(DeclaredConfigError::InvalidResourceType),
            "{source:?}: {resource_type}"
        );
    }
}

#[test]
fn source_resource_type_validation_matches_ingest_limits_and_syntax() {
    use super::{
        DeclaredConfigError, DeclaredConfigSource, MAX_INGEST_RESOURCE_TYPE_BYTES,
        MAX_PULUMI_RESOURCE_TYPE_BYTES, normalize_declared_configuration_for_source,
    };
    use std::collections::BTreeMap;

    let empty = BTreeMap::new();
    let cfn_at_limit = format!("A::{}", "A".repeat(MAX_INGEST_RESOURCE_TYPE_BYTES - 3));
    let cfn_over_limit = format!("A::{}", "A".repeat(MAX_INGEST_RESOURCE_TYPE_BYTES - 2));
    let terraform_at_limit = "a".repeat(MAX_INGEST_RESOURCE_TYPE_BYTES);
    let terraform_over_limit = "a".repeat(MAX_INGEST_RESOURCE_TYPE_BYTES + 1);
    let pulumi_component_at_limit = "G".repeat(MAX_PULUMI_RESOURCE_TYPE_BYTES);
    let pulumi_component_over_limit = "G".repeat(MAX_PULUMI_RESOURCE_TYPE_BYTES + 1);

    assert!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::CloudFormation,
            &cfn_at_limit,
            empty.clone(),
        )
        .is_ok()
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::CloudFormation,
            &cfn_over_limit,
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::CloudFormation,
            "AWS::S3::Bucket ",
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::Terraform,
            &terraform_at_limit,
            empty.clone(),
        )
        .is_ok()
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::Terraform,
            &terraform_over_limit,
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::Terraform,
            "aws_instance ",
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::OpenTofu,
            &terraform_at_limit,
            empty.clone(),
        )
        .is_ok()
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::OpenTofu,
            &terraform_over_limit,
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::Pulumi,
            &pulumi_component_at_limit,
            empty.clone(),
        )
        .is_ok()
    );
    assert_eq!(
        normalize_declared_configuration_for_source(
            DeclaredConfigSource::Pulumi,
            &pulumi_component_over_limit,
            empty.clone(),
        ),
        Err(DeclaredConfigError::InvalidResourceType)
    );
    assert_eq!(
        normalize_declared_configuration_for_source(DeclaredConfigSource::Pulumi, "Group ", empty,),
        Err(DeclaredConfigError::InvalidResourceType)
    );
}

#[test]
fn pulumi_resource_types_preserve_empty_modules_and_reject_digit_prefixes() {
    use super::{
        ConfiguredValue, DeclaredConfigError, RawProperty, RawValue,
        normalize_declared_configuration, parse_declared_value,
    };
    use std::collections::BTreeMap;

    for resource_type in [
        "AWS::S3::Bucket",
        "aws_instance",
        "aws::BucketObject",
        "Custom::Foo.Bar",
        "Custom::Foo--Bar",
        "Custom::123",
    ] {
        assert!(normalize_declared_configuration(resource_type, BTreeMap::new()).is_ok());
    }
    for resource_type in [
        "1aws:s3/bucket:Bucket",
        "aws:s3/bucket:1Bucket",
        "aws:1module:Bucket",
        "aws::1Bucket",
    ] {
        assert_eq!(
            normalize_declared_configuration(resource_type, BTreeMap::new()),
            Err(DeclaredConfigError::InvalidResourceType)
        );
        assert_eq!(
            parse_declared_value(
                resource_type,
                "Value",
                RawProperty::Present(RawValue::boolean(true)),
            ),
            ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
        );
    }
}

#[test]
fn string_and_object_key_capacity_is_compacted_before_retention() {
    use super::{MAX_VALUE_BYTES, RawValue, UnknownReason};
    use std::collections::BTreeMap;

    let mut string = String::with_capacity(MAX_VALUE_BYTES + 1);
    string.push('x');
    let raw = RawValue::string(string);
    assert!(matches!(
        &raw.kind,
        super::RawValueKind::Scalar(super::DeclaredValue::String(value))
            if value.len() == 1 && value.capacity() <= MAX_VALUE_BYTES
    ));

    let mut key = String::with_capacity(MAX_VALUE_BYTES + 1);
    key.push('x');
    let converted_raw = RawValue::object(BTreeMap::from([(key, RawValue::null())]));
    assert!(matches!(
        &converted_raw.kind,
        super::RawValueKind::Object(values)
            if values.keys().next().is_some_and(|item_key| item_key.len() == 1 && item_key.capacity() <= MAX_VALUE_BYTES)
    ));

    let oversized = RawValue::string("x".repeat(MAX_VALUE_BYTES + 1));
    assert!(matches!(
        oversized.kind,
        super::RawValueKind::Invalid(UnknownReason::ValueLimitExceeded)
    ));
}

#[test]
fn custom_type_and_normalized_lookup_at_configuration_node_limit()
-> Result<(), super::DeclaredConfigError> {
    use super::{DeclaredConfigError, DeclaredPropertyValue, DeclaredValue};
    use std::collections::BTreeMap;

    let config = |len| {
        super::normalize_declared_configuration(
            "Custom::Foo--Bar",
            BTreeMap::from([(
                String::from(" Nested . Values "),
                RawValue::array_from_iter((0..len).map(|_| RawValue::null())),
            )]),
        )
    };
    let exact = config(4094)?;
    assert!(matches!(
        exact.property("Nested. Values")?,
        DeclaredPropertyValue::Known(DeclaredValue::Array(values))
            if values.len() == 4094 && values.iter().all(|value| *value == ConfiguredValue::ExplicitNull)
    ));
    assert_eq!(
        config(4095),
        Err(DeclaredConfigError::ConfigurationLimitExceeded)
    );
    assert!(super::normalize_declared_configuration("Custom::Foo.Bar", BTreeMap::new()).is_ok());
    Ok(())
}
