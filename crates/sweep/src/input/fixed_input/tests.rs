use super::value;
use crate::sdk_test_support::TestResult;
use inventory_core::{
    catalog::runtime::BindingValue,
    record::{FieldId, Float, Key, Time, Value},
};
use std::collections::BTreeMap;

#[test]
fn converts_each_fixed_literal_scalar_without_changing_its_value() -> TestResult {
    let field = FieldId::new(7)?;
    let timestamp = Time::new(1_700_000_000, 123_456_789)?;
    let cases = [
        (
            BindingValue::String("literal".to_owned()),
            Value::Text("literal".to_owned()),
        ),
        (BindingValue::Integer(-19), Value::Int(-19)),
        (BindingValue::Boolean(true), Value::Bool(true)),
        (
            BindingValue::Float(Float::new(0.625)),
            Value::Float(Float::new(0.625)),
        ),
        (
            BindingValue::Bytes(vec![0, 127, 255].into_boxed_slice()),
            Value::Bytes(vec![0, 127, 255]),
        ),
        (BindingValue::Timestamp(timestamp), Value::Time(timestamp)),
        (
            BindingValue::Strings(vec!["a".to_owned(), "β".to_owned()].into_boxed_slice()),
            Value::List(vec![
                Value::Text("a".to_owned()),
                Value::Text("β".to_owned()),
            ]),
        ),
    ];

    cases.into_iter().try_for_each(|(binding, expected)| {
        assert_eq!(value(&binding)?, expected);
        Ok::<(), Box<dyn std::error::Error>>(())
    })?;

    let keyed = BindingValue::Object(
        vec![
            (Key::Field(field), BindingValue::String("value".to_owned())),
            (
                Key::Name("named".to_owned()),
                BindingValue::List(Box::new([])),
            ),
        ]
        .into_boxed_slice(),
    );
    assert_eq!(
        value(&keyed)?,
        Value::Map(BTreeMap::from([
            (Key::Field(field), Value::Text("value".to_owned())),
            (Key::Name("named".to_owned()), Value::List(Vec::new())),
        ]))
    );
    Ok(())
}

#[test]
fn empty_fixed_lists_and_maps_remain_present_empty_containers() -> TestResult {
    let empty_list = BindingValue::List(Box::new([]));
    let empty_map = BindingValue::Object(Box::new([]));

    assert_eq!(value(&empty_list)?, Value::List(Vec::new()));
    assert_eq!(value(&empty_map)?, Value::Map(BTreeMap::new()));
    Ok(())
}

#[test]
fn nested_fixed_values_preserve_child_order_and_map_keys() -> TestResult {
    let key = Key::Field(FieldId::new(2)?);
    let literal = BindingValue::List(
        vec![
            BindingValue::Object(
                vec![(
                    key.clone(),
                    BindingValue::List(
                        vec![BindingValue::Integer(3), BindingValue::Integer(5)].into_boxed_slice(),
                    ),
                )]
                .into_boxed_slice(),
            ),
            BindingValue::String("tail".to_owned()),
        ]
        .into_boxed_slice(),
    );
    let expected = Value::List(vec![
        Value::Map(BTreeMap::from([(
            key,
            Value::List(vec![Value::Int(3), Value::Int(5)]),
        )])),
        Value::Text("tail".to_owned()),
    ]);

    assert_eq!(value(&literal)?, expected);
    Ok(())
}

mod constraints;
mod engines;
mod literals;
mod support;
