use std::collections::BTreeMap;

use aws_smithy_types::{base64, date_time::Format};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use inventory_wire::{MemberIr, OperationIr, ServiceIr, ShapeKind};

use super::shared::{
    bool_value, bytes_value, float32_value, float64_value, int_value, list_items, map_entries,
    structure_members, text_value, time_value, timestamp_text, union_pick,
};
use super::{Capture, TestResult};

pub struct FormSlot<'a> {
    pub name: &'a str,
    pub target: inventory_wire::ShapeId,
    pub format: Option<TimestampFormat>,
    pub flattened: bool,
    pub element: bool,
}

pub enum ScalarExpectation {
    Text(String),
    Integer(i64),
    Number(f64),
    Bytes(Vec<u8>),
    Empty,
}

impl ScalarExpectation {
    pub fn matches(&self, got: &str, key: &str) -> TestResult {
        match self {
            Self::Text(expected) => {
                if got != expected {
                    return Err(
                        format!("form value for {key} is {got:?}, expected {expected:?}").into(),
                    );
                }
                Ok(())
            }
            Self::Integer(expected) => {
                if got.parse::<i64>() != Ok(*expected) {
                    return Err(format!(
                        "form numeric value for {key} mismatch: {got:?} vs {expected}"
                    )
                    .into());
                }
                Ok(())
            }
            Self::Number(expected) => {
                let parsed: f64 = got
                    .parse()
                    .map_err(|_| format!("form value for {key} is not numeric: {got:?}"))?;
                if !parsed.is_finite()
                    || !expected.is_finite()
                    || (parsed - expected).abs() > 1e-9 * expected.abs().max(1.0)
                {
                    return Err(format!(
                        "form numeric value for {key} mismatch: {got:?} vs {expected:?}"
                    )
                    .into());
                }
                Ok(())
            }
            Self::Bytes(expected) => {
                let decoded = base64::decode(got).map_err(|error| error.to_string())?;
                if &decoded != expected {
                    return Err(format!("form blob value for {key} mismatch").into());
                }
                Ok(())
            }
            Self::Empty => {
                if !got.is_empty() {
                    return Err(format!("form value for {key} expected empty, got {got:?}").into());
                }
                Ok(())
            }
        }
    }
}

#[test]
fn wire_numbers_reject_adjacent_large_integers_and_nonfinite_input() -> TestResult {
    let integer = ScalarExpectation::Integer(9_007_199_254_740_993);
    integer.matches("9007199254740993", "id")?;
    for invalid in ["9007199254740992", "9007199254740993.0", "NaN", "inf"] {
        assert!(integer.matches(invalid, "id").is_err());
    }
    assert!(
        ScalarExpectation::Number(1.25)
            .matches("NaN", "value")
            .is_err()
    );
    Ok(())
}

pub fn verify_form(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    if capture.body.is_empty() {
        return Err("query form body is empty".into());
    }
    let mut got: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (key, value) in form_urlencoded::parse(&capture.body) {
        got.entry(key.into_owned())
            .or_default()
            .push(value.into_owned());
    }
    let mut expected: BTreeMap<String, Vec<ScalarExpectation>> = BTreeMap::new();
    expected
        .entry("Action".to_owned())
        .or_default()
        .push(ScalarExpectation::Text(operation.name.as_ref().to_owned()));
    expected
        .entry("Version".to_owned())
        .or_default()
        .push(ScalarExpectation::Text(service.version.as_ref().to_owned()));
    let ec2 = service.protocol == RuntimeProtocol::Ec2Query;
    collect_form(service, ec2, members, "", &mut expected)?;
    if got.len() != expected.len() {
        return Err(format!(
            "form body has {} keys, expected {}",
            got.len(),
            expected.len()
        )
        .into());
    }
    for (key, expectations) in &expected {
        let values = got
            .get(key)
            .ok_or_else(|| format!("form body missing key {key}"))?;
        if values.len() != expectations.len() {
            return Err(format!(
                "form body key {key} has {} values, expected {}",
                values.len(),
                expectations.len()
            )
            .into());
        }
        for (got_value, expectation) in values.iter().zip(expectations) {
            expectation.matches(got_value, key)?;
        }
    }
    Ok(())
}

fn collect_form(
    service: &ServiceIr,
    ec2: bool,
    members: &[(&MemberIr, &Value)],
    prefix: &str,
    out: &mut BTreeMap<String, Vec<ScalarExpectation>>,
) -> TestResult {
    for (member, value) in members {
        let child = join(prefix, member.query_name());
        let slot = FormSlot {
            name: member.query_name(),
            target: member.target,
            format: member.timestamp_format,
            flattened: member.xml_flattened,
            element: false,
        };
        collect_form_value(service, ec2, &slot, value, &child, out)?;
    }
    Ok(())
}

fn collect_form_value(
    service: &ServiceIr,
    ec2: bool,
    slot: &FormSlot<'_>,
    value: &Value,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<ScalarExpectation>>,
) -> TestResult {
    let target = service.shape(slot.target)?;
    match &target.kind {
        ShapeKind::Structure => {
            let inner = structure_members(&target, value)?;
            collect_form(service, ec2, &inner, prefix, out)?;
        }
        ShapeKind::Union => {
            let (variant, variant_value) = union_pick(&target, value)?;
            let name = if ec2 && slot.element {
                capitalize(slot.name)
            } else {
                slot.name.to_owned()
            };
            let child = join(prefix, &name);
            let variant_slot = FormSlot {
                name: variant.query_name(),
                target: variant.target,
                format: variant.timestamp_format,
                flattened: variant.xml_flattened,
                element: true,
            };
            collect_form_value(service, ec2, &variant_slot, variant_value, &child, out)?;
        }
        ShapeKind::List(list) => {
            let items = list_items(&target, value)?;
            if items.is_empty() {
                if !ec2 {
                    out.entry(prefix.to_owned())
                        .or_default()
                        .push(ScalarExpectation::Empty);
                }
                return Ok(());
            }
            let flat = ec2 || slot.flattened;
            let item_name = list.element.xml_name_or("member");
            for (index, item) in items.iter().enumerate() {
                let mut child = prefix.to_owned();
                if !flat {
                    child.push('.');
                    child.push_str(item_name);
                }
                child.push('.');
                child.push_str(&(index + 1).to_string());
                let item_slot = FormSlot {
                    name: item_name,
                    target: list.element.target,
                    format: list.element.timestamp_format,
                    flattened: false,
                    element: true,
                };
                collect_form_value(service, ec2, &item_slot, item, &child, out)?;
            }
        }
        ShapeKind::Map(map) => {
            let entries = map_entries(&target, value)?;
            if entries.is_empty() {
                return Ok(());
            }
            let flat = ec2 || slot.flattened;
            let key_name = if ec2 {
                "key".to_owned()
            } else {
                map.key.xml_name_or("key").to_owned()
            };
            let item_name = if ec2 {
                "value".to_owned()
            } else {
                map.value.xml_name_or("value").to_owned()
            };
            let value_format = map.value.timestamp_format;
            for (index, (name, entry)) in entries.iter().enumerate() {
                let mut base = prefix.to_owned();
                if !flat {
                    base.push_str(".entry");
                }
                base.push('.');
                base.push_str(&(index + 1).to_string());
                let key_prefix = format!("{base}.{key_name}");
                let value_prefix = format!("{base}.{item_name}");
                out.entry(key_prefix)
                    .or_default()
                    .push(ScalarExpectation::Text(name.clone()));
                let value_slot = FormSlot {
                    name: item_name.as_str(),
                    target: map.value.target,
                    format: value_format,
                    flattened: false,
                    element: true,
                };
                collect_form_value(service, ec2, &value_slot, &entry, &value_prefix, out)?;
            }
        }
        _ => {
            let expectation = form_expectation(service, slot, value)?;
            out.entry(prefix.to_owned()).or_default().push(expectation);
        }
    }
    Ok(())
}

fn form_expectation(
    service: &ServiceIr,
    slot: &FormSlot<'_>,
    value: &Value,
) -> TestResult<ScalarExpectation> {
    let target = service.shape(slot.target)?;
    match &target.kind {
        ShapeKind::String | ShapeKind::Enum => {
            Ok(ScalarExpectation::Text(text_value(&target, value)?))
        }
        ShapeKind::Boolean => Ok(ScalarExpectation::Text(if bool_value(&target, value)? {
            "true".to_owned()
        } else {
            "false".to_owned()
        })),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Ok(ScalarExpectation::Integer(int_value(&target, value)?)),
        ShapeKind::Float => Ok(ScalarExpectation::Number(f64::from(float32_value(
            &target, value,
        )?))),
        ShapeKind::Double => Ok(ScalarExpectation::Number(float64_value(&target, value)?)),
        ShapeKind::Blob => Ok(ScalarExpectation::Bytes(bytes_value(&target, value)?)),
        ShapeKind::Timestamp => Ok(ScalarExpectation::Text(timestamp_text(
            time_value(&target, value)?,
            slot.format,
            &target,
            Format::DateTime,
        )?)),
        ShapeKind::Unit => Err(format!("unit value in form slot {}", slot.name).into()),
        _ => Err(format!("unsupported form scalar target {}", target.name).into()),
    }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}.{name}")
    }
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
