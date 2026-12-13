use super::*;
use inventory_core::record::{FieldId, Key, Record, Value};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn map(owner: Option<&str>) -> TestResult<Record> {
    let owner_id = FieldId::new(1)?;
    let value_id = FieldId::new(2)?;
    let mut fields = BTreeMap::from([(Key::Field(value_id), Value::Text("member".to_owned()))]);
    if let Some(owner) = owner {
        fields.insert(Key::Field(owner_id), Value::Text(owner.to_owned()));
    }
    Ok(Record::encode(&Value::Map(fields))?)
}

#[test]
fn nested_item_adds_missing_owner_without_changing_canonical_field_order() -> TestResult {
    let source = map(None)?;
    let owner_id = FieldId::new(1)?;
    let actual = nested_item(ValueRef::Map(source.root()), owner_id, "123456789012")?;
    let expected = map(Some("123456789012"))?;
    assert_eq!(actual.as_bytes(), expected.as_bytes());
    Ok(())
}

#[test]
fn nested_item_keeps_a_matching_owner_and_rejects_a_conflict() -> TestResult {
    let matching = map(Some("123456789012"))?;
    let actual = nested_item(
        ValueRef::Map(matching.root()),
        FieldId::new(1)?,
        "123456789012",
    )?;
    assert_eq!(actual.as_bytes(), matching.as_bytes());

    let conflicting = map(Some("210987654321"))?;
    assert!(matches!(
        nested_item(
            ValueRef::Map(conflicting.root()),
            FieldId::new(1)?,
            "123456789012"
        ),
        Err(SweepError::Operation(
            "nested item owner conflicts with parent"
        ))
    ));
    Ok(())
}
