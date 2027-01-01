use super::*;

fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        "[a-zé]{0,24}".prop_map(Value::Text),
        prop::collection::vec(any::<u8>(), 0..16).prop_map(Value::Bytes),
    ];
    leaf.prop_recursive(3, 32, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Value::List),
            prop::collection::btree_map("[a-z]{0,8}", inner, 0..8).prop_map(|fields| Value::Map(
                fields
                    .into_iter()
                    .map(|(key, value)| (Key::Name(key), value))
                    .collect()
            )),
        ]
    })
}

fn perturb(
    count: usize,
    flags: bool,
    fields: Vec<(usize, Value)>,
    shape_fields: Vec<(usize, Value)>,
) -> TestResult {
    let mut service = generated::populated(count, flags)?;
    for (index, value) in fields {
        set(
            &mut service,
            *ALL_KEYS.get(index).ok_or("invalid key")?,
            value,
        )?;
    }
    same_value(&service)?;
    let mut shape = shape()?;
    for (index, value) in shape_fields {
        set(
            &mut shape,
            *ALL_KEYS.get(index).ok_or("invalid key")?,
            value,
        )?;
    }
    same_value(&service_with_shapes(vec![shape])?)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1_024,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x51A9_ECA7),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]
    #[test]
    fn mixed_metadata_faults_match_the_scanned_validator(
        count in 0usize..=8,
        flags in any::<bool>(),
        fields in prop::collection::vec((0usize..ALL_KEYS.len(), value()), 0..12),
        shape_fields in prop::collection::vec((0usize..ALL_KEYS.len(), value()), 0..12),
    ) {
        let result = perturb(count, flags, fields, shape_fields);
        prop_assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn arbitrary_encoded_records_match_canonical_validation_and_first_errors(
        fields in prop::collection::btree_map(1u32..=u32::MAX, value(), 0..32),
    ) {
        let result = || -> TestResult {
            let fields_iter = fields.into_iter().map(|(id, value)| Ok((Key::Field(crate::record::FieldId::new(id)?), value)))
                .collect::<Result<BTreeMap<_, _>, RecordError>>()?;
            same_value(&Value::Map(fields_iter))
        };
        prop_assert!(result().is_ok());
    }
}
