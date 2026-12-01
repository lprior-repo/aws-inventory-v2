use super::support::{
    assert_invalid_value, compiled, compiled_inputs, field_mut, filters, first_mut, fixed_endpoint,
    reseal, with_field,
};
use crate::{input::fixed_input::value, sdk_test_support::TestResult};
use catalog_tool::overlay;
use inventory_core::{
    catalog::runtime::{BindingSource, RuntimeCatalog, RuntimeCatalogError},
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
    // "éé" is two characters in four UTF-8 bytes: exactly at the limit of two.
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
fn empty_fixed_list_and_map_compile_to_present_empty_containers() -> TestResult {
    let bytes = compiled_inputs(
        "aws.protocols#awsQuery",
        overlay::FixedValue::list([]),
        overlay::FixedValue::map(std::iter::empty::<(&str, overlay::FixedValue)>())?,
        fixed_endpoint()?,
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("fixed", "ListClusters")
        .ok_or("missing plan")?;
    let values = plan
        .bindings()
        .iter()
        .filter_map(|binding| match &binding.source {
            BindingSource::Fixed(literal) => Some(value(literal)),
            _ => None,
        })
        .collect::<Result<Vec<_>, _>>()?;

    assert_eq!(values.len(), 2);
    assert!(values.contains(&Value::List(Vec::new())));
    assert!(values.contains(&Value::Map(BTreeMap::new())));
    Ok(())
}

#[test]
fn given_forged_literal_tree_when_loaded_then_required_members_and_types_are_rechecked()
-> TestResult {
    let bytes = compiled("aws.protocols#awsQuery", filters("neptune")?)?;
    let record = Record::from_bytes(bytes)?;
    let original = Value::Map(
        record
            .root()
            .iter()?
            .map(|entry| {
                let (key, field) = entry?;
                Ok((key.to_key(), field.to_value()?))
            })
            .collect::<Result<_, inventory_core::record::RecordError>>()?,
    );
    let path_key = Key::Field(FieldId::new(1)?);
    [
        Value::List(vec![Value::Map(BTreeMap::new())]),
        Value::List(vec![Value::Bool(true)]),
    ]
    .into_iter()
    .try_for_each(|forged| {
        let mut root = original.clone();
        let plans = field_mut(field_mut(&mut root, 60_000)?, 2)?;
        let bindings = field_mut(first_mut(plans)?, 7)?;
        let Value::List(bindings) = bindings else {
            return Err("bindings absent".into());
        };
        let target = bindings
            .iter_mut()
            .find(|binding| match binding {
                Value::Map(fields) => fields
                    .get(&path_key)
                    .is_some_and(|path| *path == Value::List(vec![Value::Int(3)])),
                _ => false,
            })
            .ok_or("Filters binding absent")?;
        *field_mut(target, 3)? = forged;
        reseal(&mut root)?;
        let bytes = Record::encode(&root)?.into_bytes();
        assert!(matches!(
            RuntimeCatalog::from_bytes(&bytes),
            Err(RuntimeCatalogError::Capability)
        ));
        Ok(())
    })
}
