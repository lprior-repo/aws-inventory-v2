use std::collections::{BTreeMap, BTreeSet};

use minicbor::data::{IanaTag, Tag};

use inventory_core::record::Value;
use inventory_wire::{MemberIr, OperationIr, ServiceIr, ShapeIr, ShapeKind};

use super::shared::{
    bool_value, bytes_value, float32_value, float64_value, int_value, list_items, map_entries,
    structure_members, text_value, time_value, union_pick,
};
use super::{Capture, TestResult};

pub fn verify_cbor(
    service: &ServiceIr,
    _operation: &OperationIr,
    shape: &ShapeIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    let legacy_unit = service.legacy && matches!(shape.kind, ShapeKind::Unit);
    if legacy_unit {
        if !capture.body.is_empty() {
            return Err("legacy unit cbor body should be empty".into());
        }
        return Ok(());
    }
    if capture.body.is_empty() {
        return Err("cbor request body is empty".into());
    }
    let mut decoder = minicbor::Decoder::new(&capture.body);
    let mut expected_keys: BTreeMap<&str, (&MemberIr, &Value)> = BTreeMap::new();
    for (member, value) in members {
        expected_keys.insert(member.name.as_ref(), (member, value));
    }
    let mut seen_keys = BTreeSet::new();
    let root_count = decoder.map()?;
    if let Some(total) = root_count {
        if usize::try_from(total)? != members.len() {
            return Err(
                format!("cbor body has {total} members, expected {}", members.len()).into(),
            );
        }
        for _ in 0..total {
            cbor_root_entry(&mut decoder, service, &expected_keys, &mut seen_keys)?;
        }
    } else {
        loop {
            if decoder.datatype()? == minicbor::data::Type::Break {
                decoder.skip()?;
                break;
            }
            cbor_root_entry(&mut decoder, service, &expected_keys, &mut seen_keys)?;
        }
    }
    if seen_keys.len() != expected_keys.len() {
        return Err(format!(
            "cbor body has {} unique members, expected {}",
            seen_keys.len(),
            expected_keys.len()
        )
        .into());
    }
    if decoder.position() != capture.body.len() {
        return Err("cbor body has trailing bytes".into());
    }
    Ok(())
}

fn cbor_root_entry(
    decoder: &mut minicbor::Decoder<'_>,
    service: &ServiceIr,
    expected_keys: &BTreeMap<&str, (&MemberIr, &Value)>,
    seen_keys: &mut BTreeSet<String>,
) -> TestResult {
    let key = decoder.str()?;
    if !seen_keys.insert(key.to_owned()) {
        return Err(format!("cbor body has duplicate key {key}").into());
    }
    let (member, value) = expected_keys
        .get(key)
        .copied()
        .ok_or_else(|| format!("cbor body has unexpected key {key}"))?;
    let target = service.shape(member.target)?;
    cbor_eq(decoder, service, &target, member.timestamp_format, value)
        .map_err(|error| format!("cbor member {key}: {error}").into())
}

fn cbor_eq(
    decoder: &mut minicbor::Decoder<'_>,
    service: &ServiceIr,
    target: &ShapeIr,
    _near: Option<inventory_core::catalog::TimestampFormat>,
    value: &Value,
) -> TestResult {
    match &target.kind {
        ShapeKind::Boolean => {
            let got = decoder.bool()?;
            if got != bool_value(target, value)? {
                return Err("cbor bool mismatch".into());
            }
            Ok(())
        }
        ShapeKind::String | ShapeKind::Enum => {
            let got = decoder.str()?;
            if got != text_value(target, value)? {
                return Err("cbor string mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => {
            let got = decoder.i64()?;
            if got != int_value(target, value)? {
                return Err("cbor int mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Float => {
            let got = f64::from(decoder.f32()?);
            if got != f64::from(float32_value(target, value)?) {
                return Err("cbor float mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Double => {
            let got = decoder.f64()?;
            let expected = float64_value(target, value)?;
            if !got.is_finite()
                || !expected.is_finite()
                || (got - expected).abs() > 1e-9 * expected.abs().max(1.0)
            {
                return Err("cbor double mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Blob => {
            let got = decoder.bytes()?;
            if got != bytes_value(target, value)?.as_slice() {
                return Err("cbor blob mismatch".into());
            }
            Ok(())
        }
        ShapeKind::Timestamp => {
            let tag = decoder.tag()?;
            if tag != Tag::from(IanaTag::Timestamp) {
                return Err("cbor timestamp missing tag 1".into());
            }
            let got = decoder.f64()?;
            let time = time_value(target, value)?;
            let expected =
                aws_smithy_types::DateTime::from_secs_and_nanos(time.seconds(), time.nanoseconds())
                    .as_secs_f64();
            if !got.is_finite() || !expected.is_finite() || (got - expected).abs() > 1e-6 {
                return Err(format!("cbor timestamp mismatch: {got} vs {expected}").into());
            }
            Ok(())
        }
        ShapeKind::Unit => {
            let got = decoder.map()?;
            if let Some(len) = got {
                if len != 0 {
                    return Err("cbor unit is not an empty map".into());
                }
            } else {
                if decoder.datatype()? != minicbor::data::Type::Break {
                    return Err("cbor unit is not an empty map".into());
                }
                decoder.skip()?;
            }
            Ok(())
        }
        ShapeKind::Structure => cbor_structure(decoder, service, target, value),
        ShapeKind::Union => {
            let count = decoder.map()?;
            if !matches!(count, Some(1) | None) {
                return Err(format!("cbor union map has unexpected length {count:?}").into());
            }
            let (variant, variant_value) = union_pick(target, value)?;
            let key = decoder.str()?;
            if key != variant.name.as_ref() {
                return Err(format!("cbor union variant key {key:?} != {}", variant.name).into());
            }
            let variant_target = service.shape(variant.target)?;
            cbor_eq(
                decoder,
                service,
                &variant_target,
                variant.timestamp_format,
                variant_value,
            )?;
            if count.is_none() {
                if decoder.datatype()? != minicbor::data::Type::Break {
                    return Err("cbor union has more than one variant".into());
                }
                decoder.skip()?;
            }
            Ok(())
        }
        ShapeKind::List(list) => {
            let items = list_items(target, value)?;
            let array_len = decoder.array()?;
            if let Some(len) = array_len {
                if usize::try_from(len)? != items.len() {
                    return Err(
                        format!("cbor list has {len} items, expected {}", items.len()).into(),
                    );
                }
            }
            let element_target = service.shape(list.element.target)?;
            for item in items {
                cbor_eq(
                    decoder,
                    service,
                    element_target,
                    list.element.timestamp_format,
                    item,
                )?;
            }
            if array_len.is_none() {
                if decoder.datatype()? != minicbor::data::Type::Break {
                    return Err("cbor list has unexpected extra items".into());
                }
                decoder.skip()?;
            }
            Ok(())
        }
        ShapeKind::Map(map) => {
            let entries = map_entries(target, value)?;
            let map_len = decoder.map()?;
            if let Some(len) = map_len {
                if usize::try_from(len)? != entries.len() {
                    return Err(
                        format!("cbor map has {len} entries, expected {}", entries.len()).into(),
                    );
                }
            }
            let value_target = service.shape(map.value.target)?;
            for (key, entry) in &entries {
                let got_key = decoder.str()?;
                if got_key != key.as_str() {
                    return Err(format!("cbor map key {got_key:?} != {key}").into());
                }
                cbor_eq(
                    decoder,
                    service,
                    &value_target,
                    map.value.timestamp_format,
                    entry,
                )?;
            }
            if map_len.is_none() {
                if decoder.datatype()? != minicbor::data::Type::Break {
                    return Err("cbor map has unexpected extra entries".into());
                }
                decoder.skip()?;
            }
            Ok(())
        }
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Document | ShapeKind::Other => {
            Err(format!("unsupported cbor target {}", target.name).into())
        }
    }
}

fn cbor_structure(
    decoder: &mut minicbor::Decoder<'_>,
    service: &ServiceIr,
    target: &ShapeIr,
    value: &Value,
) -> TestResult {
    let members = structure_members(target, value)?;
    let mut lookup: BTreeMap<&str, (&MemberIr, &Value)> = BTreeMap::new();
    for (member, member_value) in &members {
        lookup.insert(member.name.as_ref(), (*member, *member_value));
    }
    let mut seen_keys = BTreeSet::new();
    let count = decoder.map()?;
    if let Some(total) = count {
        if usize::try_from(total)? != members.len() {
            return Err(format!(
                "cbor structure has {total} members, expected {}",
                members.len()
            )
            .into());
        }
        for _ in 0..total {
            cbor_structure_entry(decoder, service, &lookup, &mut seen_keys)?;
        }
    } else {
        loop {
            if decoder.datatype()? == minicbor::data::Type::Break {
                decoder.skip()?;
                break;
            }
            cbor_structure_entry(decoder, service, &lookup, &mut seen_keys)?;
        }
    }
    if seen_keys.len() != lookup.len() {
        return Err(format!(
            "cbor structure has {} unique members, expected {}",
            seen_keys.len(),
            lookup.len()
        )
        .into());
    }
    Ok(())
}

fn cbor_structure_entry(
    decoder: &mut minicbor::Decoder<'_>,
    service: &ServiceIr,
    lookup: &BTreeMap<&str, (&MemberIr, &Value)>,
    seen_keys: &mut BTreeSet<String>,
) -> TestResult {
    let key = decoder.str()?;
    if !seen_keys.insert(key.to_owned()) {
        return Err(format!("cbor structure has duplicate key {key}").into());
    }
    let (member, member_value) = lookup
        .get(key)
        .copied()
        .ok_or_else(|| format!("cbor structure has unexpected key {key}"))?;
    let member_target = service.shape(member.target)?;
    cbor_eq(
        decoder,
        service,
        member_target,
        member.timestamp_format,
        member_value,
    )
}
