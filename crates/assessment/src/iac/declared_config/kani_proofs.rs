use super::{
    ConfiguredValue, DeclaredConfigError, DeclaredPropertyValue, DeclaredValue, RawProperty,
    RawValue, UnknownReason, normalize_declared_configuration, parse_declared_value,
    parse_declared_value_with_budget,
};
use std::collections::BTreeMap;

#[kani::proof]
#[kani::unwind(32)]
fn normalized_configuration_caller_preserves_bounded_property_states() {
    let kind: u8 = kani::any();
    kani::assume(kind <= 4);
    let scalar: bool = kani::any();
    let mut properties = BTreeMap::new();
    match kind {
        0 => {}
        1 => {
            properties.insert(String::from("Value"), RawValue::null());
        }
        2 => {
            properties.insert(String::from("Value"), RawValue::boolean(scalar));
        }
        3 => {
            properties.insert(
                String::from("Value"),
                RawValue::unsupported_expression(),
            );
        }
        _ => {
            properties.insert(
                String::from("Value"),
                RawValue::invalid(UnknownReason::InvalidDeclaration),
            );
        }
    }
    let configuration = normalize_declared_configuration("AWS::S3::Bucket", properties);
    let configuration = match configuration {
        Ok(configuration) => configuration,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let value = configuration.property("Value");

    match kind {
        0 => {
            assert_eq!(value, Ok(DeclaredPropertyValue::Absent));
            kani::cover!(kind == 0, "omitted property reaches consuming lookup");
        }
        1 => {
            assert_eq!(value, Ok(DeclaredPropertyValue::ExplicitNull));
            kani::cover!(kind == 1, "explicit null reaches consuming lookup");
        }
        2 => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(scalar)))
            );
            kani::cover!(kind == 2 && !scalar, "false reaches consuming lookup");
            kani::cover!(kind == 2 && scalar, "true reaches consuming lookup");
        }
        3 => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                ))
            );
            kani::cover!(kind == 3, "unsupported encoding remains unknown at lookup");
        }
        _ => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::InvalidDeclaration
                ))
            );
            kani::cover!(kind == 4, "invalid value reason reaches lookup");
        }
    }
    kani::cover!(kind == 0, "bounded input lower boundary is reachable");
    kani::cover!(kind == 4, "bounded input upper boundary is reachable");
}

#[kani::proof]
#[kani::unwind(32)]
fn normalized_configuration_valid_to_rejected_replay_returns_no_stale_value() {
    let mut accepted_properties = BTreeMap::new();
    accepted_properties.insert(String::from("Value"), RawValue::boolean(true));
    let accepted = normalize_declared_configuration("AWS::S3::Bucket", accepted_properties);
    let accepted = match accepted {
        Ok(configuration) => configuration,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        accepted.property("Value"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    kani::cover!(
        matches!(
            accepted.property("Value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
        ),
        "accepted configuration reaches caller before rejected replay"
    );

    let mut rejected_properties = BTreeMap::new();
    rejected_properties.insert(String::from("Value"), RawValue::boolean(false));
    rejected_properties.insert(String::from("Value..Nested"), RawValue::boolean(true));
    let rejected = normalize_declared_configuration("AWS::S3::Bucket", rejected_properties);
    assert_eq!(rejected, Err(DeclaredConfigError::InvalidPropertyPath));
    kani::cover!(
        matches!(rejected, Err(DeclaredConfigError::InvalidPropertyPath)),
        "invalid replay rejects the complete configuration"
    );

    let mut recovered_properties = BTreeMap::new();
    recovered_properties.insert(String::from("Value"), RawValue::boolean(false));
    let recovered = normalize_declared_configuration("AWS::S3::Bucket", recovered_properties);
    let recovered = match recovered {
        Ok(configuration) => configuration,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        recovered.property("Value"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false)))
    );
    kani::cover!(
        matches!(
            recovered.property("Value"),
            Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(false)))
        ),
        "valid configuration recovers after rejected replay"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn normalized_configuration_known_unknown_known_keeps_exact_lookup_results() {
    let mut known_properties = BTreeMap::new();
    known_properties.insert(
        String::from("Name"),
        RawValue::from_cloudformation_literal(String::from("before")),
    );
    let Ok(known) = normalize_declared_configuration("AWS::S3::Bucket", known_properties) else {
        assert!(false);
        return;
    };
    assert_eq!(
        known.property("Name"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::String(
            String::from("before",)
        )))
    );
    kani::cover!(
        matches!(known.property("Name"), Ok(DeclaredPropertyValue::Known(_))),
        "first known normalized lookup reached"
    );

    let mut unsupported_properties = BTreeMap::new();
    unsupported_properties.insert(String::from("Name"), RawValue::unsupported_expression());
    let Ok(unsupported) =
        normalize_declared_configuration("AWS::S3::Bucket", unsupported_properties)
    else {
        assert!(false);
        return;
    };
    assert_eq!(
        unsupported.property("Name"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );
    kani::cover!(
        matches!(
            unsupported.property("Name"),
            Ok(DeclaredPropertyValue::Unknown(_))
        ),
        "unsupported normalized lookup reached after known result"
    );

    let mut recovered_properties = BTreeMap::new();
    recovered_properties.insert(
        String::from("Name"),
        RawValue::from_cloudformation_literal(String::from("after")),
    );
    let Ok(recovered) = normalize_declared_configuration("AWS::S3::Bucket", recovered_properties)
    else {
        assert!(false);
        return;
    };
    assert_eq!(
        recovered.property("Name"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::String(
            String::from("after",)
        )))
    );
    kani::cover!(
        matches!(
            recovered.property("Name"),
            Ok(DeclaredPropertyValue::Known(_))
        ),
        "recovered known normalized lookup reached"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn typed_dispatch_preserves_unicode_types_and_dynamic_reference_unknowns() {
    let scalar = parse_declared_value(
        "aws_桶-é",
        "Config",
        RawProperty::Present(RawValue::boolean(true)),
    );
    assert_eq!(scalar, ConfiguredValue::Known(DeclaredValue::Boolean(true)));
    kani::cover!(
        matches!(scalar, ConfiguredValue::Known(DeclaredValue::Boolean(true))),
        "Unicode Terraform resource type reaches typed scalar"
    );

    let dynamic_reference = RawValue::cloudformation_dynamic_reference(
        "{{resolve:secretsmanager:MySecret:SecretString::AWSPREVIOUS}}",
    );
    let dynamic_value = parse_declared_value(
        "AWS::S3::Bucket",
        "Config",
        RawProperty::Present(dynamic_reference),
    );
    assert_eq!(
        dynamic_value,
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
    kani::cover!(
        matches!(
            dynamic_value,
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        ),
        "Secrets Manager reference with omitted JSON key remains unknown"
    );

    let malformed_reference =
        RawValue::cloudformation_dynamic_reference("{{resolve:secretsmanager:}}");
    let malformed_value = parse_declared_value(
        "AWS::S3::Bucket",
        "Config",
        RawProperty::Present(malformed_reference),
    );
    assert_eq!(
        malformed_value,
        ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
    );
    kani::cover!(
        matches!(
            malformed_value,
            ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
        ),
        "malformed dynamic reference remains invalid"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn symbolic_property_kinds_preserve_their_outcomes() {
    let kind: u8 = kani::any();
    let scalar: bool = kani::any();
    let raw = match kind {
        0 => RawProperty::Absent,
        1 => RawProperty::Present(RawValue::null()),
        2 => RawProperty::Present(RawValue::boolean(scalar)),
        3 => RawProperty::Present(RawValue::unsupported_expression()),
        4 => RawProperty::Present(RawValue::from_cloudformation_literal(String::from(
            "arn:aws:s3:::bucket/home/${aws:username}/*",
        ))),
        5 => RawProperty::Present(RawValue::object(BTreeMap::from([(
            String::from("Fn::Sub"),
            RawValue::unresolved_expression(UnknownReason::UnsupportedExpression),
        )]))),
        6 => RawProperty::Present(RawValue::from_cloudformation_literal(String::from(
            "{{resolve:ssm:/myapp/ami:1}}",
        ))),
        7 => RawProperty::Present(RawValue::from_cloudformation_dynamic_reference(
            "{{resolve:secretsmanager:MySecret:SecretString::AWSPREVIOUS}}",
        )),
        9 => RawProperty::Present(RawValue::cloudformation_dynamic_reference(
            "{{resolve:secretsmanager:}}",
        )),
        10 => RawProperty::Present(RawValue::number(serde_json::Number::from(kind))),
        8 => RawProperty::Present(RawValue::from_terraform_expression("${var.image_id}")),
        _ => RawProperty::Present(RawValue::number(serde_json::Number::from(kind))),
    };
    let result = parse_declared_value("AWS::S3::Bucket", "Config.Value", raw);

    match kind {
        0 => {
            assert_eq!(result, ConfiguredValue::Absent);
            kani::cover!(kind == 0, "absence branch reachable");
        }
        1 => {
            assert_eq!(result, ConfiguredValue::ExplicitNull);
            kani::cover!(kind == 1, "explicit null branch reachable");
        }
        2 => {
            assert_eq!(
                result,
                ConfiguredValue::Known(DeclaredValue::Boolean(scalar))
            );
            kani::cover!(kind == 2 && scalar, "true scalar reachable");
            kani::cover!(kind == 2 && !scalar, "false scalar reachable");
        }
        3 | 5 | 6 | 7 | 8 => {
            assert_eq!(
                result,
                ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
            );
            kani::cover!(kind == 3, "explicit unsupported branch reachable");
            kani::cover!(kind == 5, "intrinsic expression object reachable");
            kani::cover!(
                kind == 6,
                "CloudFormation literal dynamic reference is unknown"
            );
            kani::cover!(kind == 7, "Secrets Manager optional fields are unknown");
            kani::cover!(kind == 8, "Terraform expression is unknown");
        }
        9 => {
            assert_eq!(
                result,
                ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
            );
            kani::cover!(kind == 9, "malformed dynamic reference is invalid");
        }
        4 => {
            assert_eq!(
                result,
                ConfiguredValue::Known(DeclaredValue::String(String::from(
                    "arn:aws:s3:::bucket/home/${aws:username}/*",
                )))
            );
            kani::cover!(
                kind == 4,
                "CloudFormation literal interpolation syntax preserved"
            );
        }
        _ => {
            assert_eq!(
                result,
                ConfiguredValue::Known(DeclaredValue::Number(serde_json::Number::from(kind)))
            );
            kani::cover!(kind == 10, "numeric lower boundary reachable");
            kani::cover!(kind == u8::MAX, "numeric upper boundary reachable");
        }
    }
}

#[kani::proof]
#[kani::unwind(24)]
fn bounded_configuration_lookup_preserves_absent_null_known_and_unknown() {
    let kind: u8 = kani::any();
    kani::assume(kind <= 5);
    let scalar: bool = kani::any();
    let mut properties = BTreeMap::new();
    match kind {
        0 => {}
        1 => {
            properties.insert(String::from("Config"), RawValue::null());
        }
        2 => {
            properties.insert(String::from("Config"), RawValue::boolean(scalar));
        }
        3 => {
            properties.insert(String::from("Config"), RawValue::unsupported_expression());
        }
        4 => {
            properties.insert(String::from("Config"), RawValue::terraform_expression("${"));
        }
        _ => {
            properties.insert(
                String::from("Config"),
                RawValue::object(BTreeMap::from([
                    (String::from("Known"), RawValue::boolean(true)),
                    (
                        String::from("Fn::Sub"),
                        RawValue::unresolved_expression(UnknownReason::UnsupportedExpression),
                    ),
                ])),
            );
        }
    }
    let configuration = normalize_declared_configuration("AWS::S3::Bucket", properties);
    let configuration = match configuration {
        Ok(configuration) => configuration,
        Err(
            DeclaredConfigError::EmptyResourceType
            | DeclaredConfigError::ResourceTypeTooLong
            | DeclaredConfigError::InvalidResourceType
            | DeclaredConfigError::InvalidPropertyPath
            | DeclaredConfigError::PropertyPathTooLong
            | DeclaredConfigError::DuplicatePropertyPath
            | DeclaredConfigError::TooManyProperties
            | DeclaredConfigError::ConfigurationLimitExceeded,
        ) => {
            assert!(false);
            return;
        }
    };
    let value = configuration.property("Config");
    match kind {
        0 => {
            assert_eq!(value, Ok(DeclaredPropertyValue::Absent));
            kani::cover!(kind == 0, "omitted property reachable");
        }
        1 => {
            assert_eq!(value, Ok(DeclaredPropertyValue::ExplicitNull));
            kani::cover!(kind == 1, "explicit null property reachable");
        }
        2 => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(
                    scalar
                )))
            );
            kani::cover!(kind == 2 && scalar, "true known property reachable");
            kani::cover!(kind == 2 && !scalar, "false known property reachable");
        }
        3 | 5 => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::UnsupportedExpression
                ))
            );
            kani::cover!(kind == 3, "direct unsupported property reachable");
            kani::cover!(kind == 5, "intrinsic expression property reachable");
        }
        _ => {
            assert_eq!(
                value,
                Ok(DeclaredPropertyValue::Unknown(
                    &UnknownReason::InvalidDeclaration
                ))
            );
            kani::cover!(kind == 4, "invalid property value reachable");
        }
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn root_admission_distinguishes_omission_and_null_at_node_budget_boundary() {
    let (non_null_value, alternate, has_budget): (bool, bool, bool) = kani::any();
    let (raw, admitted) = match (non_null_value, alternate) {
        (false, false) => (RawProperty::Absent, ConfiguredValue::Absent),
        (false, true) => (
            RawProperty::Present(RawValue::null()),
            ConfiguredValue::ExplicitNull,
        ),
        (true, false) => (
            RawProperty::Present(RawValue::boolean(true)),
            ConfiguredValue::Known(DeclaredValue::Boolean(true)),
        ),
        (true, true) => (
            RawProperty::Present(RawValue::unsupported_expression()),
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
        ),
    };
    let present = matches!(&raw, RawProperty::Present(_));
    let mut remaining_nodes = if has_budget { 1 } else { 0 };
    let result = parse_declared_value_with_budget("aws_s3", "Value", raw, &mut remaining_nodes);
    let expected = if present && !has_budget {
        ConfiguredValue::Unknown(UnknownReason::ValueLimitExceeded)
    } else {
        admitted
    };
    assert_eq!(result, expected);
    assert_eq!(remaining_nodes, if has_budget && !present { 1 } else { 0 });

    kani::cover!(!present && has_budget, "omission with one node left");
    kani::cover!(!present && !has_budget, "omission with no nodes left");
    kani::cover!(
        !non_null_value && alternate && has_budget,
        "null with one node left"
    );
    kani::cover!(
        !non_null_value && alternate && !has_budget,
        "null with no nodes left"
    );
    kani::cover!(
        non_null_value && !alternate && has_budget,
        "admitted scalar"
    );
    kani::cover!(
        non_null_value && !alternate && !has_budget,
        "scalar without budget"
    );
    kani::cover!(
        non_null_value && alternate && has_budget,
        "admitted unsupported value"
    );
    kani::cover!(
        non_null_value && alternate && !has_budget,
        "unsupported value without budget"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn symbolic_nesting_boundary_preserves_or_rejects_the_value() {
    let depth: u8 = kani::any();
    kani::assume(depth <= 8);
    let nested = (0..depth).fold(RawValue::boolean(true), |value, _| {
        RawValue::array(vec![value].into_boxed_slice())
    });
    let result = parse_declared_value(
        "AWS::S3::Bucket",
        "Config.Value",
        RawProperty::Present(nested),
    );

    if depth < 8 {
        assert!(matches!(result, ConfiguredValue::Known(_)));
    } else {
        assert_eq!(
            result,
            ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
        );
    }
    kani::cover!(depth == 0, "minimum depth reachable");
    kani::cover!(depth == 7, "maximum accepted depth reachable");
    kani::cover!(depth == 8, "first rejected depth reachable");
}

#[kani::proof]
#[kani::unwind(16)]
fn symbolic_invalid_context_is_rejected_before_value_normalization() {
    let resource_type_nonempty: bool = kani::any();
    let property_valid: bool = kani::any();
    let resource_type = if resource_type_nonempty {
        "AWS::S3::Bucket"
    } else {
        ""
    };
    let property = if property_valid {
        "Config.Value"
    } else {
        "Config..Value"
    };
    let result = parse_declared_value(
        resource_type,
        property,
        RawProperty::Present(RawValue::boolean(false)),
    );

    if resource_type_nonempty && property_valid {
        assert_eq!(
            result,
            ConfiguredValue::Known(DeclaredValue::Boolean(false))
        );
    } else {
        assert_eq!(
            result,
            ConfiguredValue::Unknown(UnknownReason::InvalidDeclaration)
        );
    }
    kani::cover!(
        resource_type_nonempty && property_valid,
        "valid context reachable"
    );
    kani::cover!(
        !resource_type_nonempty && property_valid,
        "empty resource type reachable"
    );
    kani::cover!(
        resource_type_nonempty && !property_valid,
        "invalid property path reachable"
    );
    kani::cover!(
        !resource_type_nonempty && !property_valid,
        "both invalid context fields reachable"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn symbolic_sensitive_depth_respects_the_limit() {
    let depth: u8 = kani::any();
    kani::assume(depth <= 7);
    let nested = (0..depth).fold(RawValue::boolean(true), |value, _| {
        RawValue::array(vec![value].into_boxed_slice())
    });
    let result = parse_declared_value(
        "AWS::S3::Bucket",
        "Secret",
        RawProperty::Present(RawValue::sensitive(Box::new(nested))),
    );

    if depth <= 6 {
        assert_eq!(result, ConfiguredValue::Known(DeclaredValue::Sensitive));
    } else {
        assert_eq!(
            result,
            ConfiguredValue::Unknown(UnknownReason::NestingLimitExceeded)
        );
    }
    kani::cover!(depth == 6, "sensitive maximum accepted depth reachable");
    kani::cover!(depth == 7, "sensitive first rejected depth reachable");
}

#[kani::proof]
#[kani::unwind(16)]
fn symbolic_sensitive_payload_is_redacted_without_losing_its_state() {
    let kind: u8 = kani::any();
    kani::assume(kind <= 2);
    let payload: u8 = kani::any();
    let value = match kind {
        0 => RawValue::null(),
        1 => RawValue::number(serde_json::Number::from(payload)),
        _ => RawValue::array(vec![RawValue::unsupported_expression()].into_boxed_slice()),
    };
    let result = parse_declared_value(
        "AWS::S3::Bucket",
        "Secret",
        RawProperty::Present(RawValue::sensitive(Box::new(value))),
    );

    match kind {
        0 => {
            assert_eq!(result, ConfiguredValue::Known(DeclaredValue::SensitiveNull));
            kani::cover!(kind == 0, "sensitive null reachable");
        }
        1 => {
            assert_eq!(result, ConfiguredValue::Known(DeclaredValue::Sensitive));
            kani::cover!(kind == 1 && payload == 0, "sensitive scalar lower bound");
            kani::cover!(
                kind == 1 && payload == u8::MAX,
                "sensitive scalar upper bound"
            );
        }
        _ => {
            assert_eq!(
                result,
                ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
            );
            kani::cover!(kind == 2, "sensitive unsupported payload reachable");
        }
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn symbolic_nested_unknown_prevents_partial_array_publication() {
    let has_unknown: bool = kani::any();
    let values = vec![
        RawValue::boolean(false),
        if has_unknown {
            RawValue::unsupported_expression()
        } else {
            RawValue::boolean(true)
        },
    ]
    .into_boxed_slice();
    let result = parse_declared_value(
        "AWS::S3::Bucket",
        "Config",
        RawProperty::Present(RawValue::array(values)),
    );

    if has_unknown {
        assert_eq!(
            result,
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        );
    } else {
        assert!(matches!(
            &result,
            ConfiguredValue::Known(DeclaredValue::Array(values))
                if values.get(1) == Some(&ConfiguredValue::Known(DeclaredValue::Boolean(true)))
        ));
    }
    kani::cover!(has_unknown, "nested unknown branch reachable");
    kani::cover!(!has_unknown, "fully known nested array reachable");
}
