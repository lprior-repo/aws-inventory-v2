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
use crate::record::{MapRef, ValueRef};

#[test]
fn misplaced_breaks_never_complete_definite_items_or_unmatched_map_keys() {
    [
        vec![0xA1, 1, 0xFF],
        vec![0xBF, 1, 0xFF],
        vec![0xA1, 0xFF, 0],
        vec![0xA1, 1, 0x81, 0xFF],
        vec![0xA1, 1, 0xC1, 0xFF],
        vec![0xA1, 1, 0xBF, 1, 0xFF],
    ]
    .into_iter()
    .for_each(|bytes| {
        assert!(matches!(
            Record::from_bytes(bytes),
            Err(RecordError::Malformed { .. })
        ));
    });
}

#[test]
fn legitimate_breaks_close_only_their_indefinite_containers() -> TestResult {
    [
        vec![0xBF, 0xFF],
        vec![0xA1, 1, 0x9F, 0xA0, 0xFF],
        vec![0xBF, 0x9F, 0xFF, 0xBF, 0xFF, 0xFF],
        vec![0xA1, 1, 0x7F, 0x61, b'x', 0xFF],
        vec![0xA1, 1, 0x5F, 0x41, 0xFF, 0xFF],
    ]
    .into_iter()
    .try_for_each(|bytes| -> TestResult {
        assert_eq!(Record::from_bytes(bytes.clone())?.as_bytes(), bytes);
        Ok(())
    })
}

#[test]
fn generic_validation_accepts_deep_unsupported_items_without_recursive_descent() -> TestResult {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.map(1)?.u8(1)?;
    (0..1024).try_for_each(|_| encoder.array(1).map(|_| ()))?;
    encoder.f32(0.0)?;
    let bytes = encoder.into_writer();

    let record = Record::from_bytes(bytes.clone())?;
    assert_eq!(record.as_bytes(), bytes);
    assert_eq!(
        ValueRef::Map(record.root()).to_value(),
        Err(RecordError::DepthLimit)
    );
    Ok(())
}

#[test]
fn every_prefix_of_generic_indefinite_cbor_is_missing_an_item_or_terminator() -> TestResult {
    let bytes = [0xBF, 1, 0x9F, 0xC2, 0x40, 0xFF, 0xFF];
    (0..bytes.len()).try_for_each(|length| -> TestResult {
        let prefix = bytes.get(..length).ok_or("prefix bounds")?;
        assert!(matches!(
            Record::from_bytes(prefix.to_vec()),
            Err(RecordError::Missing { .. })
        ));
        Ok(())
    })
}

#[test]
fn tag_prefixes_cannot_turn_breaks_into_complete_items() {
    [
        vec![0xA1, 1, 0xC1, 0xC2, 0xFF],
        vec![0xA1, 1, 0x9F, 0xC1, 0xFF, 0xFF],
        vec![0xA1, 1, 0xBF, 0xC1, 0xFF, 0, 0xFF],
        vec![0xA1, 1, 0xBF, 1, 0xC1, 0xFF, 0xFF],
    ]
    .into_iter()
    .for_each(|bytes| {
        assert!(matches!(
            MapRef::from_bytes_bounded(&bytes),
            Err(RecordError::Malformed { .. })
        ));
        assert!(matches!(
            Record::from_bytes(bytes),
            Err(RecordError::Malformed { .. })
        ));
    });
}
