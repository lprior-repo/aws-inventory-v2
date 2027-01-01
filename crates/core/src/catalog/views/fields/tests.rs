use super::*;
use crate::catalog::tests::validation::ALL_KEYS;
use crate::record::{FieldId, Key, Record, Value};
use proptest::prelude::*;
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn owned(value: Option<ValueRef<'_>>) -> Result<Option<Value>, CatalogError> {
    value
        .map(|item_value| item_value.to_value())
        .transpose()
        .map_err(Into::into)
}

#[test]
fn unknown_ids_and_names_do_not_expand_or_alias_the_fixed_table() -> TestResult {
    let record = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(CatalogKey::Name.field()?),
            Value::Text("expected".into()),
        ),
        (
            Key::Field(CatalogKey::ResourceIdentifiers.field()?),
            Value::List(vec![]),
        ),
        (
            Key::Field(FieldId::new(101)?),
            Value::Text("unknown".into()),
        ),
        (
            Key::Field(FieldId::new(u32::MAX)?),
            Value::Text("huge".into()),
        ),
        (Key::Name("Name".into()), Value::Int(123)),
    ])))?;
    let fields = Fields::new(record.root())?;
    assert_eq!(fields.text(CatalogKey::Name)?, "expected");
    assert_eq!(fields.list(CatalogKey::ResourceIdentifiers)?.count()?, 0);
    assert!(fields.get(CatalogKey::ApiVersion)?.is_none());
    assert!(std::mem::size_of_val(&fields) <= 512);
    Ok(())
}

fn scalar() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        "[a-zé]{0,32}".prop_map(Value::Text),
        prop::collection::vec(any::<u8>(), 0..32).prop_map(Value::Bytes),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xF1E1_DCA7),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]
    #[test]
    fn field_cache_and_scanned_map_return_identical_values(
        entries in prop::collection::btree_map(1u32..=u32::MAX, scalar(), 0..32),
        known in prop::collection::btree_map(1u32..=100, prop::collection::vec(scalar(), 0..8), 0..32),
    ) {
        let checked = || -> TestResult {
            let mut map = BTreeMap::new();
            for (id, value) in entries { map.insert(Key::Field(FieldId::new(id)?), value); }
            for (id, value) in known { map.insert(Key::Field(FieldId::new(id)?), Value::List(value)); }
            let record = Record::encode(&Value::Map(map))?;
            let fields = Fields::new(record.root())?;
            for key in ALL_KEYS {
                assert_eq!(owned(fields.get(*key)?)?, owned(record.root().get_field(key.field()?)?)?);
            }
            Ok(())
        };
        prop_assert!(checked().is_ok());
    }
}
