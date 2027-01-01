use super::{BuildError, RecordBuilder};
use crate::record::{
    FieldId, Float, Key, KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, Record, Time, Value, ValueRef,
};
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn nested_stream_matches_canonical_encoding_for_mixed_values() -> TestResult {
    let field = FieldId::new(8)?;
    let inner = BTreeMap::from([
        (
            Key::Name("alpha".to_owned()),
            Value::Float(Float::new(f64::NAN)),
        ),
        (
            Key::Field(FieldId::new(2)?),
            Value::Time(Time::new(-12, 345_678_901)?),
        ),
    ]);
    let values = vec![
        Value::Null,
        Value::Bool(true),
        Value::Int(i64::MIN),
        Value::Float(Float::new(f64::INFINITY)),
        Value::Float(Float::new(f64::NEG_INFINITY)),
        Value::Text("value".to_owned()),
        Value::Bytes(vec![0, 1, 255]),
        Value::Map(inner),
    ];
    let expected = Value::Map(BTreeMap::from([
        (Key::Field(field), Value::List(values)),
        (Key::Name("empty".to_owned()), Value::Map(BTreeMap::new())),
    ]));
    let expected_record = Record::encode(&expected)?;
    let mut builder = builder(4096, 32, MAX_DEPTH)?;
    builder.begin_map(None)?;
    builder.begin_list(Some(KeyRef::Field(field)))?;
    builder.scalar(None, ValueRef::Null)?;
    builder.scalar(None, ValueRef::Bool(true))?;
    builder.scalar(None, ValueRef::Int(i64::MIN))?;
    builder.scalar(None, ValueRef::Float(Float::new(f64::INFINITY)))?;
    builder.scalar(None, ValueRef::Float(Float::new(f64::NEG_INFINITY)))?;
    builder.scalar(None, ValueRef::Text("value"))?;
    builder.scalar(None, ValueRef::Bytes(&[0, 1, 255]))?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Name("alpha")),
        ValueRef::Float(Float::new(f64::NAN)),
    )?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(2)?)),
        ValueRef::Time(Time::new(-12, 345_678_901)?),
    )?;
    builder.end()?;
    builder.end()?;
    builder.begin_map(Some(KeyRef::Name("empty")))?;
    builder.end()?;
    builder.end()?;
    assert_eq!(builder.finish()?.as_bytes(), expected_record.as_bytes());
    Ok(())
}

#[test]
fn mixed_map_keys_are_sorted_by_record_key_order() -> TestResult {
    let field = FieldId::new(1)?;
    let expected = Value::Map(BTreeMap::from([
        (Key::Field(field), Value::Int(1)),
        (Key::Name("a".to_owned()), Value::Int(2)),
    ]));
    let expected_record = Record::encode(&expected)?;
    let mut builder = builder(32, 3, 1)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Name("a")), ValueRef::Int(2))?;
    builder.scalar(Some(KeyRef::Field(field)), ValueRef::Int(1))?;
    builder.end()?;
    assert_eq!(builder.finish()?.as_bytes(), expected_record.as_bytes());
    Ok(())
}

#[test]
fn builder_rejects_invalid_contexts_and_stays_terminal() -> TestResult {
    let mut root = builder(32, 8, 4)?;
    assert!(root.begin_list(None).is_err());
    assert!(root.begin_map(None).is_err());
    assert!(root.finish().is_err());

    let mut map = builder(32, 8, 4)?;
    map.begin_map(None)?;
    assert!(map.scalar(None, ValueRef::Null).is_err());
    assert!(map.end().is_err());
    assert!(map.finish().is_err());

    let mut duplicate = builder(32, 8, 4)?;
    duplicate.begin_map(None)?;
    duplicate.scalar(Some(KeyRef::Name("x")), ValueRef::Null)?;
    assert!(
        duplicate
            .scalar(Some(KeyRef::Name("x")), ValueRef::Bool(false))
            .is_err()
    );
    assert!(duplicate.finish().is_err());
    Ok(())
}

#[test]
fn wide_maps_use_bounded_key_membership_after_the_small_map_path() -> TestResult {
    let mut builder = builder(16_384, 4096, 1)?;
    builder.begin_map(None)?;
    for id in 1..=2048 {
        builder.scalar(Some(KeyRef::Field(FieldId::new(id)?)), ValueRef::Null)?;
    }
    let comparisons = builder
        .frames
        .last()
        .ok_or("root map frame absent")?
        .comparisons;
    assert!(comparisons <= 512, "wide map compared {comparisons} keys");
    builder.end()?;
    assert!(builder.finish().is_ok());
    Ok(())
}

#[test]
fn wide_map_membership_still_rejects_a_duplicate_key() -> TestResult {
    let mut builder = builder(256, 128, 1)?;
    builder.begin_map(None)?;
    for id in 1..=40 {
        builder.scalar(Some(KeyRef::Field(FieldId::new(id)?)), ValueRef::Null)?;
    }
    assert!(matches!(
        builder.scalar(Some(KeyRef::Field(FieldId::new(1)?)), ValueRef::Bool(true)),
        Err(BuildError::State("duplicate map key"))
    ));
    assert!(builder.finish().is_err());
    Ok(())
}

#[test]
fn second_root_and_unmatched_or_unfinished_containers_are_rejected() -> TestResult {
    let mut second = builder(32, 4, 2)?;
    second.begin_map(None)?;
    second.end()?;
    assert!(second.begin_map(None).is_err());
    assert!(second.finish().is_err());

    let mut unmatched = builder(32, 4, 2)?;
    assert!(unmatched.end().is_err());
    assert!(unmatched.finish().is_err());

    let mut unfinished = builder(32, 4, 2)?;
    unfinished.begin_map(None)?;
    assert!(matches!(unfinished.finish(), Err(BuildError::State(_))));
    Ok(())
}

#[test]
fn limits_are_inclusive_and_failures_are_terminal() -> TestResult {
    let mut exact = builder(1, 1, 1)?;
    exact.begin_map(None)?;
    exact.end()?;
    assert_eq!(exact.finish()?.as_bytes(), &[0xa0]);

    let mut bytes = builder(2, 2, 1)?;
    bytes.begin_map(None)?;
    bytes.scalar(Some(KeyRef::Name("x")), ValueRef::Null)?;
    assert!(bytes.end().is_err());
    assert!(bytes.finish().is_err());
    let mut nodes = builder(16, 1, 1)?;
    nodes.begin_map(None)?;
    assert!(
        nodes
            .scalar(Some(KeyRef::Field(FieldId::new(1)?)), ValueRef::Null)
            .is_err()
    );
    assert!(nodes.finish().is_err());

    let mut depth = builder(16, 4, 1)?;
    depth.begin_map(None)?;
    assert!(
        depth
            .begin_map(Some(KeyRef::Field(FieldId::new(1)?)))
            .is_err()
    );
    assert!(depth.finish().is_err());

    assert!(RecordBuilder::new(0, 1, 1).is_err());
    assert!(RecordBuilder::new(MAX_RECORD_BYTES.saturating_add(1), 1, 1).is_err());
    assert!(RecordBuilder::new(1, 0, 1).is_err());
    assert!(RecordBuilder::new(1, MAX_RECORD_BYTES.saturating_add(1), 1).is_err());
    assert!(RecordBuilder::new(1, 1, 0).is_err());
    assert!(RecordBuilder::new(1, 1, MAX_DEPTH.saturating_add(1)).is_err());
    Ok(())
}

#[test]
fn header_size_matches_the_cbor_header_width_at_every_boundary() -> TestResult {
    for length in [
        0,
        23,
        24,
        255,
        256,
        65_535,
        65_536,
        u64::from(u32::MAX),
        u64::from(u32::MAX).saturating_add(1),
    ] {
        let mut encoder = minicbor::Encoder::new(Vec::new());
        encoder.array(length)?;
        assert_eq!(
            super::encoding::header_size(usize::try_from(length)?),
            encoder.into_writer().len(),
            "{length}"
        );
    }
    Ok(())
}

fn builder(bytes: usize, nodes: usize, depth: usize) -> Result<RecordBuilder, BuildError> {
    RecordBuilder::new(bytes, nodes, depth)
}

#[test]
fn unordered_map_runs_preserve_canonical_bytes_across_power_of_two_boundaries() -> TestResult {
    for count in [31, 32, 33, 63, 64, 65, 127, 128, 129, 511, 512, 513] {
        let mut expected = BTreeMap::new();
        let mut stream = builder(65_536, 4096, 1)?;
        stream.begin_map(None)?;
        for index in 0..count {
            let id = (index * 137) % 521 + 1;
            let name = format!("k{id}");
            let key = if index % 3 == 0 {
                KeyRef::Name(&name)
            } else {
                KeyRef::Field(FieldId::new(id)?)
            };
            let value = i64::from(index);
            stream.scalar(Some(key), ValueRef::Int(value))?;
            assert!(expected.insert(key.to_key(), Value::Int(value)).is_none());
        }
        stream.end()?;
        assert_eq!(stream.finish()?, Record::encode(&Value::Map(expected))?);
    }
    Ok(())
}

#[test]
fn duplicate_in_any_run_is_rejected_at_insertion_after_dense_prefix() -> TestResult {
    for duplicate in [1, 32, 33, 64, 65, 96, 112, 120, 124, 126] {
        let mut stream = builder(4096, 512, 1)?;
        stream.begin_map(None)?;
        for id in 1..=126 {
            let key = if id == 65 {
                KeyRef::Name("split")
            } else {
                KeyRef::Field(FieldId::new(id)?)
            };
            stream.scalar(Some(key), ValueRef::Null)?;
        }
        let repeated = if duplicate == 65 {
            KeyRef::Name("split")
        } else {
            KeyRef::Field(FieldId::new(duplicate)?)
        };
        assert!(matches!(
            stream.scalar(Some(repeated), ValueRef::Null),
            Err(BuildError::State("duplicate map key"))
        ));
        assert!(stream.finish().is_err());
    }
    Ok(())
}

#[test]
fn reverse_order_does_not_fall_back_to_scanning_after_65536_keys() -> TestResult {
    let mut stream = builder(600_000, 66_000, 1)?;
    stream.begin_map(None)?;
    for id in (1..=65_537).rev() {
        stream.scalar(Some(KeyRef::Field(FieldId::new(id)?)), ValueRef::Null)?;
    }
    let before = stream.frames.last().ok_or("missing frame")?.comparisons;
    assert!(matches!(
        stream.scalar(Some(KeyRef::Field(FieldId::new(1)?)), ValueRef::Null),
        Err(BuildError::State("duplicate map key"))
    ));
    let after = stream.frames.last().ok_or("missing frame")?.comparisons;
    assert!(after - before <= 20);
    Ok(())
}
