use super::{EncodeError, integer};
use crate::ir::{ShapeIr, ShapeKind};
use inventory_core::record::Value;

fn shape(kind: ShapeKind) -> ShapeIr {
    ShapeIr {
        name: kind.name().into(),
        kind,
        xml_name: None,
        xml_namespace: None,
        timestamp_format: None,
        media_type: None,
        streaming: false,
        members: Box::default(),
        error: None,
        always_emitted: Box::default(),
        by_name: Box::default(),
        by_json_name: Box::default(),
        by_xml_name: Box::default(),
    }
}

#[test]
fn signed_integer_boundaries_preserve_values_or_reject_overflow() {
    for (kind, min, max) in [
        (ShapeKind::Byte, -128, 127),
        (ShapeKind::Short, -32_768, 32_767),
        (ShapeKind::Integer, -2_147_483_648, 2_147_483_647),
        (ShapeKind::IntEnum, -2_147_483_648, 2_147_483_647),
        (ShapeKind::Long, i64::MIN, i64::MAX),
    ] {
        check_boundaries(kind, min, max);
    }
}

fn check_boundaries(kind: ShapeKind, min: i64, max: i64) {
    let target = shape(kind);
    let probes = [
        min,
        min.saturating_add(1),
        max,
        max.saturating_sub(1),
        0,
        -1,
        min.checked_sub(1).map_or(-4_294_967_296, |input| input),
        max.checked_add(1).map_or(4_294_967_296, |input| input),
    ];
    for input in probes {
        let encoded = integer(&target, &Value::Int(input));
        let correct = if (min..=max).contains(&input) {
            matches!(encoded, Ok(value) if value == input)
        } else {
            matches!(encoded, Err(EncodeError::Invalid(_)))
        };
        assert!(
            correct,
            "{} input {input} produced {encoded:?}",
            target.name
        );
    }
}

#[test]
fn integer_requires_both_an_integer_shape_and_an_integer_value() {
    assert!(integer(&shape(ShapeKind::String), &Value::Int(1)).is_err());
    assert!(integer(&shape(ShapeKind::Long), &Value::Bool(true)).is_err());
}
