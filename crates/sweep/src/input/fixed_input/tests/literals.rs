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

use super::support::{
    assert_invalid_value, compiled, compiled_inputs, field_id, field_mut, filters, first_mut,
    fixed_endpoint, reseal, with_field,
};
use crate::sdk_test_support::TestResult;
use catalog_tool::overlay;
use inventory_core::{
    catalog::runtime::{RuntimeCatalog, RuntimeCatalogError},
    record::{FieldId, Float, Key, Record, Value},
};
use std::collections::BTreeMap;

const PROTOCOL: &str = "aws.protocols#awsJson1_0";

fn accepted(result: Result<Vec<u8>, Box<dyn std::error::Error>>) -> TestResult {
    RuntimeCatalog::from_bytes(&result?)?;
    Ok(())
}

fn rejected(result: Result<Vec<u8>, Box<dyn std::error::Error>>) -> TestResult {
    match result {
        Ok(_) => Err("literal past its bound was compiled".into()),
        Err(error) => assert_invalid_value(error.as_ref()),
    }
}
fn rejected_bounds(result: Result<Vec<u8>, Box<dyn std::error::Error>>) -> TestResult {
    let error = result
        .err()
        .ok_or("literal beyond compiled bounds was accepted")?;
    let Some(present_error) = error.downcast_ref::<overlay::NameError>() else {
        return Err(format!("expected literal-bounds rejection, got {error}").into());
    };
    assert_eq!(present_error.value, "fixed: literal bounds exceeded");
    Ok(())
}

fn float(value: f64) -> overlay::FixedValue {
    overlay::FixedValue::Float(Float::new(value))
}

#[test]
fn ratio_accepts_inclusive_bounds_and_rejects_the_next_float_outside_them() -> TestResult {
    let above_one = f64::from_bits(1.0_f64.to_bits() + 1);
    let below_zero = -f64::from_bits(1);

    accepted(compiled(PROTOCOL, with_field("Ratio", float(0.0))?))?;
    accepted(compiled(PROTOCOL, with_field("Ratio", float(1.0))?))?;
    rejected(compiled(PROTOCOL, with_field("Ratio", float(below_zero))?))?;
    rejected(compiled(PROTOCOL, with_field("Ratio", float(above_one))?))
}

#[test]
fn payload_accepts_two_bytes_and_rejects_three() -> TestResult {
    accepted(compiled(
        PROTOCOL,
        with_field("Payload", overlay::FixedValue::Bytes(vec![1, 2]))?,
    ))?;
    rejected(compiled(
        PROTOCOL,
        with_field("Payload", overlay::FixedValue::Bytes(vec![1, 2, 3]))?,
    ))
}

#[test]
fn unicode_length_counts_characters_so_two_characters_fit_and_three_do_not() -> TestResult {
    accepted(compiled(
        PROTOCOL,
        with_field("Unicode", overlay::FixedValue::String("éé".into()))?,
    ))?;
    rejected(compiled(
        PROTOCOL,
        with_field("Unicode", overlay::FixedValue::String("ééé".into()))?,
    ))
}

#[test]
fn nested_fixed_literals_reject_collection_key_member_and_range_violations() -> TestResult {
    rejected_bounds(compiled(
        PROTOCOL,
        with_field(
            "Values",
            overlay::FixedValue::Strings(vec!["neptune".to_owned(); 65]),
        )?,
    ))?;
    rejected_bounds(compiled(
        PROTOCOL,
        with_field(
            "StringMap",
            overlay::FixedValue::map([(
                "x".repeat(16_385),
                overlay::FixedValue::String("value".to_owned()),
            )])?,
        )?,
    ))?;
    rejected(compiled(
        PROTOCOL,
        with_field("Unknown", overlay::FixedValue::String("value".to_owned()))?,
    ))?;
    rejected(compiled(
        PROTOCOL,
        with_field("Threshold", overlay::FixedValue::Integer(8))?,
    ))
}

#[test]
fn empty_fixed_list_and_map_remain_present_for_every_supported_protocol() -> TestResult {
    [
        "aws.protocols#awsJson1_0",
        "aws.protocols#awsJson1_1",
        "smithy.protocols#rpcv2Cbor",
        "aws.protocols#awsQuery",
        "aws.protocols#ec2Query",
        "aws.protocols#restJson1",
        "aws.protocols#restXml",
    ]
    .into_iter()
    .try_for_each(|protocol| {
        let bytes = compiled_inputs(
            protocol,
            overlay::FixedValue::list([]),
            overlay::FixedValue::map(std::iter::empty::<(&str, overlay::FixedValue)>())?,
            fixed_endpoint()?,
        )?;
        let input = super::support::invoke_input(&bytes)?;
        let Value::Map(fields) = input else {
            return Err("input map absent".into());
        };
        assert_eq!(
            fields.get(&Key::Field(field_id("Filters")?)),
            Some(&Value::List(Vec::new())),
            "{protocol}"
        );
        assert_eq!(
            fields.get(&Key::Field(field_id("Attributes")?)),
            Some(&Value::Map(BTreeMap::new())),
            "{protocol}"
        );
        Ok::<(), Box<dyn std::error::Error>>(())
    })
}

#[test]
fn given_forged_literal_tree_when_loaded_then_required_members_and_types_are_rechecked()
-> TestResult {
    let bytes = compiled("aws.protocols#awsQuery", filters("neptune")?)?;
    let record = Record::from_bytes(bytes)?;
    let original = Value::Map(
        record
            .root()
            .try_iter()?
            .map(|entry| {
                let (key, field) = entry?;
                Ok((key.to_key(), field.to_value()?))
            })
            .collect::<Result<_, inventory_core::record::RecordError>>()?,
    );
    let path_key = Key::Field(FieldId::new(1)?);
    let filters_id = field_id("Filters")?.value();
    [
        Value::List(vec![Value::Map(BTreeMap::new())]),
        Value::List(vec![Value::Bool(true)]),
    ]
    .into_iter()
    .try_for_each(|forged| {
        let mut root = original.clone();
        let plans = field_mut(field_mut(&mut root, 60_000)?, 2)?;
        let bindings = field_mut(first_mut(plans)?, 7)?;
        let Value::List(list_bindings) = bindings else {
            return Err("bindings absent".into());
        };
        let target = list_bindings
            .iter_mut()
            .find(|binding| match binding {
                Value::Map(fields) => fields.get(&path_key).is_some_and(|path| {
                    *path == Value::List(vec![Value::Int(i64::from(filters_id))])
                }),
                _ => false,
            })
            .ok_or("Filters binding absent")?;
        *field_mut(target, 3)? = forged;
        reseal(&mut root)?;
        let resolved_bytes = Record::encode(&root)?.into_bytes();
        assert!(matches!(
            RuntimeCatalog::from_bytes(&resolved_bytes),
            Err(RuntimeCatalogError::Capability)
        ));
        Ok(())
    })
}
