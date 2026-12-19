use super::{
    ConfiguredValue, DeclaredPropertyValue, DeclaredValue, RawValue, UnknownReason,
    decision::{ValueDispatch, dispatch_value},
    normalize_declared_configuration,
};
use std::collections::BTreeMap;
use std::mem::discriminant;

#[kani::proof]
#[kani::unwind(16)]
fn public_parser_bridges_omission_null_and_boolean_dispatch() {
    let (present, is_null, scalar): (bool, bool, bool) = kani::any();
    kani::cover!(!present, "omitted property input reachable");
    kani::cover!(present && is_null, "explicit null input reachable");
    kani::cover!(
        present && !is_null && !scalar,
        "false scalar input reachable"
    );
    kani::cover!(present && !is_null && scalar, "true scalar input reachable");
    let dispatched = if !present {
        ConfiguredValue::Absent
    } else {
        let raw = if is_null {
            RawValue::null()
        } else {
            RawValue::boolean(scalar)
        };
        match dispatch_value(raw.kind) {
            ValueDispatch::Ready(value) => value,
            ValueDispatch::Array(_) | ValueDispatch::Object(_) | ValueDispatch::Sensitive(_) => {
                assert!(false);
                return;
            }
        }
    };
    let caller_raw = if !present {
        super::RawProperty::Absent
    } else if is_null {
        super::RawProperty::Present(RawValue::null())
    } else {
        super::RawProperty::Present(RawValue::boolean(scalar))
    };
    let called = super::parse_declared_value("AWS::S3::Bucket", "Value", caller_raw);
    let expected = if !present {
        ConfiguredValue::Absent
    } else if is_null {
        ConfiguredValue::ExplicitNull
    } else {
        ConfiguredValue::Known(DeclaredValue::Boolean(scalar))
    };
    assert_eq!(dispatched, expected);
    assert_eq!(called, expected);
}

#[kani::proof]
fn concrete_dispatch_keeps_null_distinct_from_boolean_payloads() {
    let (is_null, scalar): (bool, bool) = kani::any();
    let raw = if is_null {
        RawValue::null()
    } else {
        RawValue::boolean(scalar)
    };
    let result = dispatch_value(raw.kind);
    if is_null {
        assert!(matches!(
            result,
            ValueDispatch::Ready(ConfiguredValue::ExplicitNull)
        ));
    } else {
        assert!(matches!(
            result,
            ValueDispatch::Ready(ConfiguredValue::Known(DeclaredValue::Boolean(value)))
                if value == scalar
        ));
    }
    kani::cover!(is_null, "explicit null reaches dispatch");
    kani::cover!(!is_null && !scalar, "false reaches dispatch");
    kani::cover!(!is_null && scalar, "true reaches dispatch");
}

#[kani::proof]
fn concrete_dispatch_preserves_unresolved_and_invalid_reasons() {
    let (invalid, high, low): (bool, bool, bool) = kani::any();
    let reason = match (high, low) {
        (false, false) => UnknownReason::UnsupportedExpression,
        (false, true) => UnknownReason::InvalidDeclaration,
        (true, false) => UnknownReason::NestingLimitExceeded,
        (true, true) => UnknownReason::ValueLimitExceeded,
    };
    let expected = discriminant(&reason);
    let raw = if invalid {
        RawValue::invalid(reason)
    } else {
        RawValue::unresolved_expression(reason)
    };
    let result = dispatch_value(raw.kind);
    assert!(matches!(
        result,
        ValueDispatch::Ready(ConfiguredValue::Unknown(reason))
            if discriminant(&reason) == expected
    ));
    kani::cover!(invalid, "invalid raw value reaches dispatch");
    kani::cover!(!invalid, "unresolved raw value reaches dispatch");
}

#[kani::proof]
#[kani::unwind(64)]
fn normalized_configuration_preserves_unicode_type_null_omission_and_unknown() {
    let properties = BTreeMap::from([
        (String::from("Known"), RawValue::boolean(true)),
        (String::from("Null"), RawValue::null()),
        (
            String::from("Reference"),
            RawValue::cloudformation_dynamic_reference(
                "{{resolve:secretsmanager:MySecret:SecretString::AWSPREVIOUS}}",
            ),
        ),
    ]);
    let configuration = normalize_declared_configuration("aws_桶-é", properties);
    let configuration = match configuration {
        Ok(configuration) => configuration,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(configuration.resource_type(), "aws_桶-é");
    assert_eq!(
        configuration.property("Known"),
        Ok(DeclaredPropertyValue::Known(&DeclaredValue::Boolean(true)))
    );
    assert_eq!(
        configuration.property("Null"),
        Ok(DeclaredPropertyValue::ExplicitNull)
    );
    assert_eq!(
        configuration.property("Omitted"),
        Ok(DeclaredPropertyValue::Absent)
    );
    assert_ne!(
        configuration.property("Null"),
        configuration.property("Omitted")
    );
    assert_eq!(
        configuration.property("Reference"),
        Ok(DeclaredPropertyValue::Unknown(
            &UnknownReason::UnsupportedExpression
        ))
    );

    let reference = RawValue::cloudformation_dynamic_reference(
        "{{resolve:secretsmanager:MySecret:SecretString::AWSPREVIOUS}}",
    );
    assert_eq!(
        super::parse_declared_value(
            "AWS::S3::Bucket",
            "Reference",
            super::RawProperty::Present(reference),
        ),
        ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
    );
}
