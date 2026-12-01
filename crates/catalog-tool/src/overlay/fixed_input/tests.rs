use super::FixedValue;
use crate::overlay::NameError;
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_duplicate_structure_key_when_built_then_rejected_naming_the_key() -> TestResult {
    let error = FixedValue::structure([
        ("Name", FixedValue::String("first".into())),
        ("Name", FixedValue::String("second".into())),
    ])
    .err()
    .ok_or("duplicate structure key was accepted")?;
    assert_eq!(
        error,
        NameError {
            value: "duplicate fixed-input key: Name".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn given_duplicate_map_key_when_built_then_rejected_naming_the_key() -> TestResult {
    let error = FixedValue::map([
        ("owner", FixedValue::String("inventory".into())),
        ("owner", FixedValue::String("shadow".into())),
    ])
    .err()
    .ok_or("duplicate map key was accepted")?;
    assert_eq!(
        error,
        NameError {
            value: "duplicate fixed-input key: owner".to_owned(),
        }
    );
    Ok(())
}

#[test]
fn given_distinct_keys_when_built_then_every_entry_is_retained() -> TestResult {
    assert_eq!(
        FixedValue::structure([
            ("Name", FixedValue::String("engine".into())),
            ("Values", FixedValue::Strings(vec!["neptune".to_owned()])),
        ])?,
        FixedValue::Structure(BTreeMap::from([
            ("Name".to_owned(), FixedValue::String("engine".into())),
            (
                "Values".to_owned(),
                FixedValue::Strings(vec!["neptune".to_owned()]),
            ),
        ])),
    );
    assert_eq!(
        FixedValue::map([
            ("owner", FixedValue::String("inventory".into())),
            ("secondary", FixedValue::String("audit".into())),
        ])?,
        FixedValue::Map(BTreeMap::from([
            ("owner".to_owned(), FixedValue::String("inventory".into())),
            ("secondary".to_owned(), FixedValue::String("audit".into())),
        ])),
    );
    Ok(())
}
