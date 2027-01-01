use super::{RuntimeCatalogError, bounded, choose, integer_value, list, optional_bool};
use crate::record::{FieldId, Key, Record, Value};

fn map_record(entries: Vec<(u32, Value)>) -> Result<Record, RuntimeCatalogError> {
    let map = entries
        .into_iter()
        .map(|(key, value)| Ok((Key::Field(FieldId::new(key)?), value)))
        .collect::<Result<_, RuntimeCatalogError>>()?;
    Ok(Record::encode(&Value::Map(map))?)
}

fn list_record(entries: Vec<Value>) -> Result<Record, RuntimeCatalogError> {
    map_record(vec![(1, Value::List(entries))])
}

#[test]
fn choose_first_match_and_reject_missing() -> Result<(), RuntimeCatalogError> {
    let choices = [(1, 'a'), (2, 'b'), (2, 'c')];
    assert_eq!(choose(1, &choices)?, 'a');
    assert_eq!(choose(2, &choices)?, 'b');
    assert!(matches!(
        choose(0, &choices),
        Err(RuntimeCatalogError::Capability)
    ));
    assert!(matches!(
        choose(-1, &choices),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn optional_bool_missing_defaults_false_and_typed_rejection() -> Result<(), RuntimeCatalogError> {
    let missing = map_record(vec![])?;
    assert!(!optional_bool(missing.root(), 1)?);
    let true_map = map_record(vec![(1, Value::Bool(true))])?;
    assert!(optional_bool(true_map.root(), 1)?);
    let false_map = map_record(vec![(1, Value::Bool(false))])?;
    assert!(!optional_bool(false_map.root(), 1)?);
    let int_map = map_record(vec![(1, Value::Int(1))])?;
    assert!(matches!(
        optional_bool(int_map.root(), 1),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn bounded_limit_and_parse_failure() -> Result<(), RuntimeCatalogError> {
    let two = list_record(vec![Value::Int(7), Value::Int(8)])?;
    assert_eq!(bounded(list(two.root(), 1)?, integer_value, 2)?, vec![7, 8]);
    let three = list_record(vec![Value::Int(7), Value::Int(8), Value::Int(9)])?;
    assert!(matches!(
        bounded(list(three.root(), 1)?, integer_value, 2),
        Err(RuntimeCatalogError::Bounds)
    ));
    let text = list_record(vec![Value::Text("x".into())])?;
    assert!(matches!(
        bounded(list(text.root(), 1)?, integer_value, 2),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn bounded_checks_capacity_before_parsing_the_next_entry() -> Result<(), RuntimeCatalogError> {
    let empty = list_record(vec![])?;
    assert!(bounded(list(empty.root(), 1)?, integer_value, 0)?.is_empty());
    let mixed = list_record(vec![Value::Int(-1), Value::Bool(false)])?;
    let entries = list(mixed.root(), 1)?;
    for limit in [0, 1] {
        let mut parsed = Vec::new();
        let result = bounded(
            entries,
            |value| {
                let number = integer_value(value)?;
                parsed.push(number);
                Ok(number)
            },
            limit,
        );
        assert!(matches!(result, Err(RuntimeCatalogError::Bounds)));
        assert_eq!(parsed.len(), limit);
    }
    assert!(matches!(
        bounded(entries, integer_value, 2),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}
