use super::FixedValue;
use crate::overlay::NameError;
use crate::plans::Model;
use serde_json::json;
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn collection_model(member_max: usize, shape_max: usize) -> serde_json::Value {
    json!({
        "smithy": "2.0",
        "shapes": {
            "n#Service": {
                "type": "service",
                "version": "2020-01-01",
                "operations": [{"target": "n#Put"}],
            },
            "n#Put": {
                "type": "operation",
                "input": {"target": "n#Input"},
                "output": {"target": "smithy.api#Unit"},
            },
            "n#Input": {
                "type": "structure",
                "members": {
                    "List": {
                        "target": "n#StringList",
                        "traits": {"smithy.api#length": {"max": member_max}},
                    },
                    "Structure": {
                        "target": "n#Value",
                        "traits": {"smithy.api#length": {"max": member_max}},
                    },
                    "Map": {
                        "target": "n#StringMap",
                        "traits": {"smithy.api#length": {"max": member_max}},
                    },
                },
            },
            "n#StringList": {
                "type": "list",
                "member": {"target": "smithy.api#String"},
                "traits": {"smithy.api#length": {"max": shape_max}},
            },
            "n#Value": {
                "type": "structure",
                "members": {
                    "one": {"target": "smithy.api#String"},
                    "two": {"target": "smithy.api#String"},
                },
                "traits": {"smithy.api#length": {"max": shape_max}},
            },
            "n#StringMap": {
                "type": "map",
                "key": {"target": "smithy.api#String"},
                "value": {"target": "smithy.api#String"},
                "traits": {"smithy.api#length": {"max": shape_max}},
            },
        },
    })
}

#[test]
fn given_two_entries_when_matched_then_member_and_shape_lengths_are_each_enforced() -> TestResult {
    let entries = || {
        [
            ("one", FixedValue::String("first".into())),
            ("two", FixedValue::String("second".into())),
        ]
    };
    let cases = [
        (
            "List",
            FixedValue::Strings(vec!["first".to_owned(), "second".to_owned()]),
        ),
        (
            "List",
            FixedValue::list(entries().map(|(_, item_value)| item_value)),
        ),
        ("Structure", FixedValue::structure(entries())?),
        ("Map", FixedValue::map(entries())?),
    ];
    for (member_max, shape_max, accepted) in [(2, 2, true), (1, 2, false), (2, 1, false)] {
        let value = collection_model(member_max, shape_max);
        let model = Model::parse(&value, "sample")?;
        for (path, input) in &cases {
            let (member, shape) = model
                .resolve_member("Put", "input", path)?
                .ok_or("collection member missing")?;
            assert_eq!(
                super::matches(&model, member, &shape, input),
                accepted,
                "{path} member max {member_max} shape max {shape_max}"
            );
        }
    }
    Ok(())
}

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
