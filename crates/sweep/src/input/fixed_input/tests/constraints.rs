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
    Failure, assert_invalid_value, compiled, field_id, filter_input, filters, invoke_input,
    literal_mut, reject_resealed, with_field,
};
use crate::sdk_test_support::TestResult;
use catalog_tool::overlay::FixedValue;
use inventory_core::record::{Float, Key, Value};

fn accepted_field(protocol: &str, literal: FixedValue, field: &str) -> Result<Value, Failure> {
    let input = invoke_input(&compiled(protocol, literal)?)?;
    Ok(filter_input(&input, field)?.clone())
}

#[test]
fn given_duplicate_names_when_constructing_structures_and_maps_then_both_are_rejected() -> TestResult
{
    let structure = FixedValue::structure([
        ("Name", FixedValue::String("engine".into())),
        ("Name", FixedValue::String("instance".into())),
    ])
    .err()
    .ok_or("duplicate structure key accepted")?;
    assert_eq!(structure.value, "duplicate fixed-input key: Name");
    let map = FixedValue::map([
        ("owner", FixedValue::String("inventory".into())),
        ("owner", FixedValue::String("other".into())),
    ])
    .err()
    .ok_or("duplicate map key accepted")?;
    assert_eq!(map.value, "duplicate fixed-input key: owner");
    Ok(())
}

#[test]
fn given_model_enums_and_patterns_when_literals_compiled_then_only_conforming_values_survive()
-> TestResult {
    let accepted = [
        ("Mode", FixedValue::Integer(1), Value::Int(1)),
        ("Mode", FixedValue::Integer(7), Value::Int(7)),
        (
            "Legacy",
            FixedValue::String("owned".into()),
            Value::Text("owned".into()),
        ),
        (
            "Legacy",
            FixedValue::String("shared".into()),
            Value::Text("shared".into()),
        ),
        (
            "Label",
            FixedValue::String("ok-7".into()),
            Value::Text("ok-7".into()),
        ),
    ];
    accepted
        .into_iter()
        .try_for_each(|(field, value, expected)| {
            let actual =
                accepted_field("aws.protocols#awsJson1_0", with_field(field, value)?, field)?;
            assert_eq!(actual, expected);
            Ok::<(), Failure>(())
        })?;

    let rejected = [
        ("Mode", FixedValue::Integer(0)),
        ("Mode", FixedValue::Integer(6)),
        ("Legacy", FixedValue::String("owner".into())),
        ("Label", FixedValue::String("ok-8".into())),
        ("Label", FixedValue::String("bad-7".into())),
        ("Unsupported", FixedValue::String("a".into())),
    ];
    rejected.into_iter().try_for_each(|(field, value)| {
        let error = compiled("aws.protocols#awsJson1_0", with_field(field, value)?)
            .err()
            .ok_or("invalid scalar compiled")?;
        assert_invalid_value(error.as_ref())
    })
}

#[test]
fn given_float_width_boundaries_when_compiled_then_f32_endpoints_and_f64_max_bounds_hold()
-> TestResult {
    for number in [f64::from(f32::MAX), -f64::from(f32::MAX)] {
        let actual = accepted_field(
            "smithy.protocols#rpcv2Cbor",
            with_field("Single", FixedValue::Float(Float::new(number)))?,
            "Single",
        )?;
        assert_eq!(actual, Value::Float(Float::new(number)));
    }
    for number in [
        f64::from(f32::MAX).next_up(),
        -f64::from(f32::MAX).next_up(),
        f64::MAX,
    ] {
        let error = compiled(
            "smithy.protocols#rpcv2Cbor",
            with_field("Single", FixedValue::Float(Float::new(number)))?,
        )
        .err()
        .ok_or("out-of-width float compiled")?;
        assert_invalid_value(error.as_ref())?;
    }
    let actual = accepted_field(
        "aws.protocols#awsJson1_0",
        with_field("Wide", FixedValue::Float(Float::new(f64::MAX)))?,
        "Wide",
    )?;
    assert_eq!(actual, Value::Float(Float::new(f64::MAX)));
    Ok(())
}

#[test]
fn given_forged_float_outside_f32_width_when_catalog_loaded_then_capability_rejects_it()
-> TestResult {
    let bytes = compiled("smithy.protocols#rpcv2Cbor", filters("neptune")?)?;
    reject_resealed(&bytes, |root| {
        let Value::List(literal) = literal_mut(root, "Filters")? else {
            return Err("Filters list absent".into());
        };
        let Value::Map(filter) = literal.first_mut().ok_or("filter missing")? else {
            return Err("filter structure missing".into());
        };
        filter.insert(
            Key::Field(field_id("Single")?),
            Value::Float(Float::new(f64::MAX)),
        );
        Ok(())
    })
}
