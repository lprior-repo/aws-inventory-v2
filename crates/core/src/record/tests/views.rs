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

use super::{Record, RecordError, TestResult};
use crate::record::{FieldId, Key, ListRef, Value, ValueRef};
use minicbor::data::Type;
use std::collections::BTreeMap;

fn target_after(payload: impl IntoIterator<Item = u8>) -> TestResult<Record> {
    let bytes = [0xA2, 1].into_iter().chain(payload).chain([2, 3]).collect();
    Ok(Record::from_bytes(bytes)?)
}

fn assert_target(record: &Record) -> TestResult {
    match record.root().get_field(FieldId::new(2)?)? {
        Some(ValueRef::Int(value)) => assert_eq!(value, 3),
        other => return Err(format!("wrong sibling: {other:?}").into()),
    }
    Ok(())
}

#[test]
fn borrowed_catalog_projections_never_coerce_scalar_kinds() {
    let raw: &[u8] = b"\xffA\xfe";
    for value in [
        ValueRef::Null,
        ValueRef::Bool(true),
        ValueRef::Bool(false),
        ValueRef::Int(i64::MIN),
        ValueRef::Int(0),
        ValueRef::Int(i64::MAX),
        ValueRef::Text(""),
        ValueRef::Text("9223372036854775807"),
        ValueRef::Bytes(b""),
        ValueRef::Bytes(b"7"),
        ValueRef::Bytes(raw),
    ] {
        assert_eq!(
            value.as_text().is_some(),
            matches!(value, ValueRef::Text(_))
        );
        assert_eq!(
            value.as_bytes().is_some(),
            matches!(value, ValueRef::Bytes(_))
        );
        assert_eq!(value.as_int().is_some(), matches!(value, ValueRef::Int(_)));
        assert!(value.as_map().is_none());
        assert!(value.as_list().is_none());
    }
    assert_eq!(ValueRef::Text("7").as_text(), Some("7"));
    assert_eq!(ValueRef::Bytes(raw).as_bytes(), Some(raw));
    assert_eq!(ValueRef::Int(i64::MIN).as_int(), Some(i64::MIN));
    assert_eq!(ValueRef::Int(i64::MAX).as_int(), Some(i64::MAX));
}

#[test]
fn adding_a_text_field_splices_canonical_entries_in_key_order() -> TestResult {
    let first = FieldId::new(1)?;
    let middle = FieldId::new(3)?;
    let last = FieldId::new(9)?;
    let source = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(first), Value::Text("one".to_owned())),
        (Key::Field(last), Value::Bytes(vec![1, 2, 3])),
    ])))?;
    let actual = Record::from_map_ref_with_text_field(source.root(), middle, "owner")?;
    let expected = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(first), Value::Text("one".to_owned())),
        (Key::Field(middle), Value::Text("owner".to_owned())),
        (Key::Field(last), Value::Bytes(vec![1, 2, 3])),
    ])))?;
    assert_eq!(actual.as_bytes(), expected.as_bytes());
    Ok(())
}

#[test]
fn adding_a_text_field_rejects_an_existing_key() -> TestResult {
    let field = FieldId::new(1)?;
    let source = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field),
        Value::Text("existing".to_owned()),
    )])))?;
    assert!(matches!(
        Record::from_map_ref_with_text_field(source.root(), field, "owner"),
        Err(RecordError::DuplicateKey { .. })
    ));
    Ok(())
}

#[test]
fn definite_scalars_preserve_skip_errors_and_sibling_offsets() {
    use minicbor::Decoder;

    let values: &[&[u8]] = &[
        &[0],
        &[0x18, 0],
        &[0x19, 1, 0],
        &[0x1a, 0, 0, 0, 1],
        &[0x1b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
        &[0x40],
        &[0x43, 0xff, 0x80, 0xa1],
        &[0x59, 0, 1, 0],
        &[0x60],
        &[0x62, 0xc2, 0xa2],
        &[0x78, 1, b'a'],
        &[0x62, 0xc2, 0xff],
        &[0x7b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
    ];
    for value in values {
        let input = [&[0xf6][..], *value, &[0xd8, 0x63, 0xff]].concat();
        for end in 2..=input.len() {
            let mut expected = Decoder::new(&input[..end]);
            expected.set_position(1);
            let mut actual = expected.clone();
            let reference = expected.skip().map_err(RecordError::from);
            assert_eq!(super::super::skip::value(&mut actual), reference);
            assert_eq!(actual.position(), expected.position());
        }
    }
}

#[test]
fn nested_list_storage_ends_at_the_list_and_excludes_following_siblings() -> TestResult {
    // {1: [7, 8], 2: 3}: the list under key 1 occupies exactly 0x82 7 8.
    let record = Record::from_bytes(vec![0xA2, 1, 0x82, 7, 8, 2, 3])?;
    let Some(ValueRef::List(list)) = record.root().get_field(FieldId::new(1)?)? else {
        return Err("field 1 is not a list".into());
    };
    assert_eq!(list.encoded_storage(), &[0x82, 7, 8]);
    assert_target(&record)
}

#[test]
fn replace_text_field_preserves_siblings_and_checks_type_and_presence() -> TestResult {
    let f1 = FieldId::new(1)?;
    let f2 = FieldId::new(2)?;
    let f3 = FieldId::new(3)?;
    let f9 = FieldId::new(9)?;
    let original = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(f1), Value::Int(7)),
        (
            Key::Field(f2),
            Value::Text("arn:aws:lambda:us-east-1:123456789012:function:my-fn:$LATEST".into()),
        ),
        (
            Key::Field(f3),
            Value::List(vec![Value::Int(1), Value::Int(2)]),
        ),
    ])))?;
    let shortened = "arn:aws:lambda:us-east-1:123456789012:function:my-fn";
    let updated = original.root().replace_text_field(f2, shortened)?;
    let expected = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(f1), Value::Int(7)),
        (Key::Field(f2), Value::Text(shortened.into())),
        (
            Key::Field(f3),
            Value::List(vec![Value::Int(1), Value::Int(2)]),
        ),
    ])))?;
    assert_eq!(updated.as_bytes(), expected.as_bytes());
    // Also exercise shrinking across the 23/24-byte CBOR length-header boundary.
    let tiny = updated.root().replace_text_field(f2, "short")?;
    assert!(matches!(
        tiny.root().get_field(f2)?,
        Some(ValueRef::Text("short"))
    ));
    assert!(matches!(tiny.root().get_field(f1)?, Some(ValueRef::Int(7))));
    assert!(matches!(
        original.root().replace_text_field(f1, "nope"),
        Err(RecordError::KindMismatch { .. })
    ));
    assert!(matches!(
        original.root().replace_text_field(f9, "nope"),
        Err(RecordError::Missing { .. })
    ));
    Ok(())
}

#[test]
fn lookup_skips_nested_indefinite_forms_without_allocating_a_skip_stack() -> TestResult {
    let record = Record::from_bytes(vec![0xA2, 1, 0x82, 0x9F, 0xFF, 0, 2, 3])?;

    assert_target(&record)
}

#[test]
fn list_access_skips_unselected_indefinite_children_but_rejects_selected_ones() -> TestResult {
    let record = Record::from_bytes(vec![0xA1, 1, 0x82, 0x9F, 0xFF, 0])?;
    let Some(ValueRef::List(list)) = record.root().get_field(FieldId::new(1)?)? else {
        return Err("expected list".into());
    };

    assert!(matches!(list.get(1)?, Some(ValueRef::Int(0))));
    assert!(matches!(
        list.get(0),
        Err(RecordError::IndefiniteLength { offset: 1 })
    ));
    Ok(())
}

fn mixed_groups() -> [Vec<u8>; 4] {
    [
        vec![0x82, 0x9F, 0xFF, 0],
        vec![
            0x82, 0xBF, 0x81, 0, 0x9F, 0xA1, 0xF5, 0xFA, 0, 0, 0, 0, 0xFF, 0xFF, 0,
        ],
        vec![
            0x9F, 0x82, 0x9F, 0xFF, 0, 0xBF, 0x61, b'k', 0xD8, 99, 0x9F, 0xFF, 0xFF, 0xFF,
        ],
        vec![0x9F, 0x7F, 0x61, b'x', 0xFF, 0x5F, 0x41, 0xFF, 0xFF, 0xFF],
    ]
}

#[test]
fn generic_skip_preserves_boundaries_in_mixed_definite_and_indefinite_groups() -> TestResult {
    mixed_groups()
        .into_iter()
        .try_for_each(|payload| assert_target(&target_after(payload)?))
}

#[test]
fn unknown_tags_are_skipped_unselected_but_rejected_selected() -> TestResult {
    let record = target_after([0xD8, 99, 0])?;

    assert_target(&record)?;

    assert!(matches!(
        record.root().get_field(FieldId::new(1)?),
        Err(RecordError::Tag { .. })
    ));
    Ok(())
}

#[test]
fn narrow_floats_are_skipped_unselected_but_rejected_selected() -> TestResult {
    let record = target_after([0xFA, 0, 0, 0, 0])?;

    assert_target(&record)?;
    assert!(matches!(
        record.root().get_field(FieldId::new(1)?),
        Err(RecordError::FloatType {
            type_name: "f32",
            ..
        })
    ));
    Ok(())
}

#[test]
fn generic_nested_keys_are_rejected_before_a_view_can_be_created() {
    assert_eq!(
        Record::from_bytes(vec![0xA2, 1, 0xA1, 0xF5, 0, 2, 3]),
        Err(RecordError::KeyType {
            found: Type::Bool,
            offset: 3
        })
    );
}

#[test]
fn skipped_depth_thirty_three_is_not_subject_to_conversion_depth_policy() -> TestResult {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.map(2)?.u8(1)?;
    (0..32).try_for_each(|_| encoder.array(1).map(|_| ()))?;
    encoder.null()?.u8(2)?.u8(3)?;
    let record = Record::from_bytes(encoder.into_writer())?;

    assert_target(&record)?;
    assert_eq!(
        ValueRef::Map(record.root()).to_value(),
        Err(RecordError::DepthLimit)
    );
    Ok(())
}

#[test]
fn allocation_free_skip_keeps_supported_container_headers_and_sibling_positions() -> TestResult {
    let bytes = vec![
        0xA2, 1, 0x83, 0x81, 0xF6, 0xA1, 1, 0, 0xC1, 0x82, 0, 0, 2, 3,
    ];
    let record = Record::from_bytes(bytes)?;

    assert_target(&record)
}

#[test]
fn list_ref_rejects_structurally_malformed_items_that_skip_would_swallow() {
    assert!(matches!(
        ListRef::from_bytes(&[0x81, 0xBF, 0x01, 0xFF]),
        Err(RecordError::Malformed { .. })
    ));

    assert!(ListRef::from_bytes(&[0x81, 0xBF, 0x01, 0x02, 0xFF]).is_ok());
}

#[test]
fn list_ref_enforces_the_record_size_limit_and_one_definite_array() -> TestResult {
    let payload = crate::record::MAX_RECORD_BYTES.saturating_sub(6);
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(1)?.bytes(&vec![0; payload])?;
    let largest = encoder.into_writer();
    assert_eq!(largest.len(), crate::record::MAX_RECORD_BYTES);
    assert_eq!(ListRef::from_bytes(&largest)?.encoded_bytes()?, largest);

    let mut next_encoder = minicbor::Encoder::new(Vec::new());
    next_encoder
        .array(1)?
        .bytes(&vec![0; payload.saturating_add(1)])?;
    assert_eq!(
        ListRef::from_bytes(&next_encoder.into_writer()).err(),
        Some(RecordError::SizeLimit)
    );

    assert_eq!(
        ListRef::from_bytes(&[0x81, 1, 2]).err(),
        Some(RecordError::NotOneItem { offset: 2 })
    );
    assert_eq!(
        ListRef::from_bytes(&[0x9F, 0xFF]).err(),
        Some(RecordError::IndefiniteLength { offset: 0 })
    );
    assert!(ListRef::from_bytes(&[0xA0]).is_err());
    Ok(())
}

#[test]
fn map_view_round_trips_original_encoded_bytes() -> TestResult {
    let record = Record::from_bytes(vec![0xa1, 1, 2])?;
    assert_eq!(record.root().as_bytes()?, record.as_bytes());
    Ok(())
}

#[test]
fn nested_map_view_excludes_following_sibling_bytes() -> TestResult {
    let record = Record::from_bytes(vec![0xa2, 1, 0xa1, 1, 2, 2, 3])?;
    let Some(ValueRef::Map(map)) = record.root().get_field(FieldId::new(1)?)? else {
        return Err("nested map absent".into());
    };
    assert_eq!(map.as_bytes()?, &[0xa1, 1, 2]);
    Ok(())
}

#[test]
fn nested_map_record_copy_excludes_sibling_and_revalidates_payload() -> TestResult {
    let parent = Record::from_bytes(vec![0xa2, 1, 0xa1, 1, 2, 2, 3])?;
    let Some(ValueRef::Map(child)) = parent.root().get_field(FieldId::new(1)?)? else {
        return Err("nested map absent".into());
    };
    let standalone = Record::from_map_ref(child)?;
    assert_eq!(standalone.as_bytes(), &[0xa1, 1, 2]);
    assert!(matches!(
        standalone.root().get_field(FieldId::new(1)?)?,
        Some(ValueRef::Int(2))
    ));

    for malformed in [vec![0xa1, 0], vec![0xa2, 2, 0, 1, 0], vec![0xa1, 1, 0xff]] {
        assert!(super::super::Record::from_bytes(malformed.clone()).is_err());
        assert!(super::super::MapRef::from_bytes(&malformed).is_err());
    }
    Ok(())
}

#[test]
fn borrowed_map_encoder_canonicalizes_integer_width_and_rejects_unsupported_scalars() -> TestResult
{
    let noncanonical_int = [0xa1, 0x01, 0x18, 0x01];
    let map = super::super::MapRef::from_container_bytes(&noncanonical_int, 32)?;
    let canonical = Record::from_map_ref(map)?;
    assert_eq!(canonical.as_bytes(), &[0xa1, 0x01, 0x01]);

    let f32_value = [0xa1, 0x01, 0xfa, 0, 0, 0, 0];
    let resolved_map = super::super::MapRef::from_container_bytes(&f32_value, 32)?;
    assert!(Record::from_map_ref(resolved_map).is_err());

    let unknown_tag = [0xa1, 0x01, 0xd8, 0x63, 0x00];
    let record_map = super::super::MapRef::from_container_bytes(&unknown_tag, 32)?;
    assert!(Record::from_map_ref(record_map).is_err());
    Ok(())
}

#[test]
fn borrowed_map_encoder_enforces_supported_depth() -> TestResult {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.map(1)?.u8(1)?;
    for _ in 0..=super::super::MAX_DEPTH {
        encoder.map(1)?.u8(1)?;
    }
    encoder.null()?;
    let parent = Record::from_bytes(encoder.into_writer())?;
    let Some(ValueRef::Map(child)) = parent.root().get_field(FieldId::new(1)?)? else {
        return Err("nested map absent".into());
    };
    assert!(matches!(
        Record::from_map_ref(child),
        Err(RecordError::DepthLimit)
    ));
    Ok(())
}

#[test]
fn canonical_prefix_fast_path_covers_all_scalar_types() -> TestResult {
    use crate::record::{Float, Key, Time, Value, extract::canonical_bytes};
    use std::collections::BTreeMap;
    let source = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Field(FieldId::new(1000)?),
            Value::List(vec![
                Value::Null,
                Value::Bool(true),
                Value::Int(i64::MIN),
                Value::Int(i64::MAX),
                Value::Float(Float::new(f64::NAN)),
                Value::Float(Float::new(-0.0)),
                Value::Time(Time::new(-100, 999_999_999)?),
                Value::Bytes(vec![1; 256]),
            ]),
        ),
        (Key::Name("field".into()), Value::Text("snowman ☃".into())),
    ])))?;
    assert_eq!(canonical_bytes(source.root()), Some(source.as_bytes()));
    let wide = [0xa1, 1, 0x18, 1];
    assert_eq!(
        canonical_bytes(crate::record::MapRef::from_container_bytes(&wide, 32)?),
        None
    );
    Ok(())
}

#[test]
fn fast_copy_refuses_ambiguous_map_keys_and_noncanonical_encodings() {
    use crate::record::{MapRef, extract::canonical_bytes};

    for bytes in [
        &[0xa2, 1, 0, 1, 0][..],
        &[0xa2, 2, 0, 1, 0],
        &[0xa1, 0x18, 1, 0],
        &[0xb8, 1, 1, 0],
        &[0xa1, 1, 0xfb, 0x7f, 0xf8, 0, 0, 0, 0, 0, 1],
        &[0xa1, 1, 0x82, 0],
    ] {
        assert!(canonical_bytes(MapRef { bytes }).is_none(), "{bytes:?}");
    }
}
