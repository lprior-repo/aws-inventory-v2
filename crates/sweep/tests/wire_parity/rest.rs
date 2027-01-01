use std::collections::BTreeMap;

use aws_smithy_types::{base64, date_time::Format, primitive::Encoder};
use inventory_core::catalog::TimestampFormat;
use inventory_core::record::{Key, Value};
use inventory_wire::{Binding, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind};

use super::shared::{
    bool_value, bytes_value, float32_value, float64_value, int_value, list_items, text_value,
    time_value, timestamp_text,
};
use super::{Capture, TestResult};

pub fn verify_rest_json(
    service: &ServiceIr,
    shape: &ShapeIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    fields: &BTreeMap<Key, Value>,
    capture: &Capture,
) -> TestResult {
    verify_rest_slots(service, shape, operation, members, capture)?;
    let payload = shape
        .members
        .iter()
        .find(|member| member.binding == Binding::Payload);
    let document_members: Vec<&MemberIr> = shape
        .members
        .iter()
        .filter(|member| member.binding == Binding::Document)
        .collect();
    let nonempty;
    match payload {
        Some(member) => {
            let target = service.shape(member.target)?;
            let value = fields
                .get(&Key::Field(member.field))
                .ok_or_else(|| format!("rest json payload member {} absent", member.name))?;
            match &target.kind {
                ShapeKind::Blob => {
                    let expected = bytes_value(&target, value)?;
                    if capture.body.as_ref() != expected.as_slice() {
                        return Err("rest json payload blob body mismatch".into());
                    }
                    nonempty = true;
                }
                ShapeKind::String | ShapeKind::Enum => {
                    let expected = text_value(&target, value)?;
                    let got = std::str::from_utf8(&capture.body)?;
                    if got != expected {
                        return Err(format!(
                            "rest json payload text body mismatch: {got:?} vs {expected:?}"
                        )
                        .into());
                    }
                    nonempty = true;
                }
                ShapeKind::Structure | ShapeKind::Union | ShapeKind::Document => {
                    let parsed = super::json::parse_json_without_duplicate_keys(&capture.body)?;
                    if service.legacy
                        && matches!(target.kind, ShapeKind::Structure)
                        && matches!(value, Value::Null)
                    {
                        if parsed != serde_json::json!({}) {
                            return Err(
                                "legacy rest json structure payload should be empty object".into(),
                            );
                        }
                    } else {
                        let expected = super::json::json_value(
                            service,
                            &target,
                            member.timestamp_format,
                            value,
                        )?;
                        super::json::json_eq_deep(&parsed, &expected, service, &target)?;
                    }
                    nonempty = true;
                }
                _ => {
                    return Err(
                        format!("unsupported rest json payload shape {}", target.name).into(),
                    );
                }
            }
        }
        None if !document_members.is_empty() => {
            let root_members: Vec<(&MemberIr, &Value)> = if members
                .iter()
                .all(|(member, _)| member.binding == Binding::Document)
            {
                members.to_vec()
            } else {
                document_members
                    .iter()
                    .filter_map(|member| {
                        members
                            .iter()
                            .find(|(found, _)| found.field == member.field)
                            .copied()
                    })
                    .collect()
            };
            let parsed = super::json::parse_json_without_duplicate_keys(&capture.body)?;
            let object = parsed
                .as_object()
                .ok_or("rest json document body is not an object")?;
            if object.len() != root_members.len() {
                return Err(format!(
                    "rest json document body has {} keys, expected {}",
                    object.len(),
                    root_members.len()
                )
                .into());
            }
            for (member, value) in &root_members {
                let target = service.shape(member.target)?;
                let expected =
                    super::json::json_value(service, target, member.timestamp_format, value)?;
                let got = object.get(member.json_name()).ok_or_else(|| {
                    format!("rest json body missing document member {}", member.name)
                })?;
                super::json::json_eq_deep(got, &expected, service, target)?;
            }
            nonempty = true;
        }
        None => {
            if !capture.body.is_empty() {
                return Err(format!(
                    "rest json body expected empty, got {} bytes",
                    capture.body.len()
                )
                .into());
            }
            nonempty = false;
        }
    }
    if nonempty && capture.body.is_empty() {
        return Err("rest json body is empty".into());
    }
    Ok(())
}

pub fn verify_rest_slots(
    service: &ServiceIr,
    shape: &ShapeIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    if capture.method != operation.method {
        return Err(format!(
            "REST method {} does not match modeled method {}",
            capture.method, operation.method
        )
        .into());
    }
    verify_rest_route(service, shape, operation, members, capture)?;
    let query_pairs = parse_query_pairs(capture)?;
    for literal in &operation.uri.query {
        let values = query_pairs
            .get(literal.key.as_ref())
            .ok_or_else(|| format!("uri literal query key {} missing", literal.key))?;
        if let Some(expected) = literal.value.as_deref() {
            if !values.iter().any(|candidate| candidate == expected) {
                return Err(format!(
                    "uri literal query key {} has unexpected values",
                    literal.key
                )
                .into());
            }
        }
    }
    for (member, value) in members {
        match &member.binding {
            Binding::Header(name) => verify_header(service, member, name.as_str(), value, capture)?,
            Binding::PrefixHeaders(prefix) => {
                verify_prefix_headers(service, member, prefix, value, capture)?
            }
            _ => {}
        }
    }
    check_query_members(service, shape, members, &query_pairs)
}

pub(super) fn verify_query_bindings(
    service: &ServiceIr,
    shape: &ShapeIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    check_query_members(service, shape, members, &parse_query_pairs(capture)?)
}

fn check_query_members(
    service: &ServiceIr,
    shape: &ShapeIr,
    members: &[(&MemberIr, &Value)],
    query_pairs: &BTreeMap<String, Vec<String>>,
) -> TestResult {
    for (member, value) in members {
        match &member.binding {
            Binding::Query(name) => verify_query_member(
                service,
                FormSlot {
                    name,
                    target: member.target,
                    format: member.timestamp_format,
                },
                value,
                query_pairs,
            )?,
            Binding::QueryParams => {
                verify_query_params(service, member, value, shape, query_pairs)?
            }
            _ => {}
        }
    }
    Ok(())
}

fn verify_rest_route(
    service: &ServiceIr,
    shape: &ShapeIr,
    operation: &OperationIr,
    members: &[(&MemberIr, &Value)],
    capture: &Capture,
) -> TestResult {
    let s3 = service.sdk_id.as_deref() == Some("S3");
    let mut expected = String::new();
    let mut bucket = None;
    for segment in &operation.uri.segments {
        match segment {
            inventory_wire::UriSegment::Literal(literal) => expected.push_str(literal),
            inventory_wire::UriSegment::Label {
                member: position,
                greedy,
            } => {
                let member = shape
                    .member(*position)
                    .ok_or("modeled URI label member is absent")?;
                let value = members
                    .iter()
                    .find(|(found, _)| found.field == member.field)
                    .map(|(_, value)| *value)
                    .ok_or_else(|| format!("modeled URI label {} is absent", member.name))?;
                let target = service.shape(member.target)?;
                let text =
                    scalar_slot_text(service, target, member.timestamp_format, value, false)?;
                if text.is_empty() {
                    return Err(format!("modeled URI label {} is empty", member.name).into());
                }
                if s3 && member.name.as_ref() == "Bucket" {
                    bucket = Some(strict_encode(&text));
                } else {
                    let encoded = strict_encode(&text);
                    if *greedy {
                        expected.push_str(&encoded.replace("%2F", "/"));
                    } else {
                        expected.push_str(&encoded);
                    }
                }
            }
        }
    }
    if !expected.starts_with('/') {
        expected.insert(0, '/');
    }
    if let Some(present_bucket) = bucket {
        let suffix = expected.strip_prefix('/').unwrap_or(expected.as_str());
        expected = format!("/{present_bucket}/{suffix}");
    }
    if capture.uri.path() != expected {
        return Err(format!(
            "REST route path {:?} does not match modeled path {expected:?}",
            capture.uri.path()
        )
        .into());
    }
    Ok(())
}

fn parse_query_pairs(capture: &Capture) -> TestResult<BTreeMap<String, Vec<String>>> {
    let mut pairs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let query = capture.uri.query().unwrap_or_default();
    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        pairs
            .entry(key.into_owned())
            .or_default()
            .push(value.into_owned());
    }
    Ok(pairs)
}

fn verify_query_member(
    service: &ServiceIr,
    slot: FormSlot<'_>,
    value: &Value,
    pairs: &BTreeMap<String, Vec<String>>,
) -> TestResult {
    let target = service.shape(slot.target)?;
    let values = pairs.get(slot.name).map_or(&[][..], Vec::as_slice);
    let (item, expected) = match (&target.kind, value) {
        (ShapeKind::List(list), Value::List(items)) => (
            FormSlot {
                name: slot.name,
                target: list.element.target,
                format: list.element.timestamp_format,
            },
            items.as_slice(),
        ),
        (ShapeKind::List(_), _) => return Err("query list has non-list input".into()),
        _ => (slot, std::slice::from_ref(value)),
    };
    if values.len() != expected.len() {
        return Err(format!(
            "query member {} has {} values, expected {}",
            item.name,
            values.len(),
            expected.len()
        )
        .into());
    }
    for (actual, current_value) in values.iter().zip(expected) {
        form_expectation(service, &item, current_value)?.matches(actual, item.name)?;
    }
    Ok(())
}

fn verify_query_params(
    service: &ServiceIr,
    member: &MemberIr,
    value: &Value,
    shape: &ShapeIr,
    pairs: &BTreeMap<String, Vec<String>>,
) -> TestResult {
    let ShapeKind::Map(map) = &service.shape(member.target)?.kind else {
        return Err("query params member is not a map".into());
    };
    let Value::Map(entries) = value else {
        return Err("query params value is not a map".into());
    };
    for (key, entry) in entries {
        let Key::Name(name) = key else {
            return Err("query params key is not text".into());
        };
        if shape
            .members
            .iter()
            .any(|other| matches!(&other.binding, Binding::Query(query_key) if query_key.as_ref() == name))
        {
            continue;
        }
        verify_query_member(
            service,
            FormSlot {
                name,
                target: map.value.target,
                format: map.value.timestamp_format,
            },
            entry,
            pairs,
        )?;
    }
    Ok(())
}

fn verify_header(
    service: &ServiceIr,
    member: &MemberIr,
    name: &str,
    value: &Value,
    capture: &Capture,
) -> TestResult {
    let target = service.shape(member.target)?;
    let header = capture
        .headers
        .get(name)
        .ok_or_else(|| format!("header {} missing", member.name))?;
    let got_text = header.to_str().map_err(|error| error.to_string())?;
    match &target.kind {
        ShapeKind::List(list) => {
            let items = list_items(&target, value)?;
            let element_target = service.shape(list.element.target)?;
            for (index, item) in items.iter().enumerate() {
                let expected = scalar_slot_text(
                    service,
                    &element_target,
                    list.element.timestamp_format,
                    item,
                    true,
                )?;
                if !got_text.contains(&expected) {
                    return Err(format!(
                        "header {} item {index} value {expected:?} not present in {got_text:?}",
                        member.name
                    )
                    .into());
                }
            }
            Ok(())
        }
        _ => {
            let expected =
                scalar_slot_text(service, &target, member.timestamp_format, value, true)?;
            compare_slot_text(&got_text, &expected, &target, &member.name)?;
            Ok(())
        }
    }
}

fn verify_prefix_headers(
    service: &ServiceIr,
    member: &MemberIr,
    prefix: &str,
    value: &Value,
    capture: &Capture,
) -> TestResult {
    let ShapeKind::Map(map) = &service.shape(member.target)?.kind else {
        return Err("prefix header member is not a map".into());
    };
    let Value::Map(entries) = value else {
        return Err("prefix header input is not a map".into());
    };
    let item_target = service.shape(map.value.target)?;
    for (key, entry) in entries {
        let Key::Name(name) = key else {
            return Err("prefix header name is not text".into());
        };
        let header_name = format!("{prefix}{name}");
        let header = capture
            .headers
            .get(header_name.as_str())
            .ok_or_else(|| format!("prefix header {header_name} missing"))?;
        let got_text = header.to_str().map_err(|error| error.to_string())?;
        let expected = scalar_slot_text(
            service,
            item_target,
            map.value.timestamp_format,
            entry,
            true,
        )?;
        compare_slot_text(got_text, &expected, item_target, member.name.as_ref())?;
    }
    Ok(())
}

fn scalar_slot_text(
    _service: &ServiceIr,
    target: &ShapeIr,
    near: Option<TimestampFormat>,
    value: &Value,
    header: bool,
) -> TestResult<String> {
    match &target.kind {
        ShapeKind::String | ShapeKind::Enum => {
            if header && target.media_type.is_some() {
                Ok(base64::encode(bytes_value(target, value)?))
            } else {
                Ok(text_value(target, value)?)
            }
        }
        ShapeKind::Boolean => Ok(if bool_value(target, value)? {
            "true".to_owned()
        } else {
            "false".to_owned()
        }),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Ok(Encoder::from(int_value(target, value)?)
            .encode()
            .to_string()),
        ShapeKind::Float => Ok(Encoder::from(f64::from(float32_value(target, value)?))
            .encode()
            .to_string()),
        ShapeKind::Double => Ok(Encoder::from(float64_value(target, value)?)
            .encode()
            .to_string()),
        ShapeKind::Blob => Ok(base64::encode(bytes_value(target, value)?)),
        ShapeKind::Timestamp => {
            let fallback = if header {
                Format::HttpDate
            } else {
                Format::DateTime
            };
            Ok(timestamp_text(
                time_value(target, value)?,
                near,
                target,
                fallback,
            )?)
        }
        _ => Err(format!("unsupported slot scalar target {}", target.name).into()),
    }
}

fn compare_slot_text(got: &str, expected: &str, target: &ShapeIr, member_name: &str) -> TestResult {
    match &target.kind {
        ShapeKind::Float | ShapeKind::Double => {
            let got_number: f64 = got
                .parse()
                .map_err(|_| format!("header {member_name} numeric text {got:?}"))?;
            let expected_number: f64 = expected
                .parse()
                .map_err(|_| format!("header {member_name} expected numeric text {expected:?}"))?;
            if (got_number - expected_number).abs() > 1e-9 * expected_number.abs().max(1.0) {
                return Err(format!(
                    "header {member_name} numeric mismatch {got:?} vs {expected:?}"
                )
                .into());
            }
            Ok(())
        }
        ShapeKind::Blob => {
            let got_bytes = base64::decode(got).map_err(|error| error.to_string())?;
            let expected_bytes = base64::decode(expected).map_err(|error| error.to_string())?;
            if got_bytes != expected_bytes {
                return Err(format!("header {member_name} blob mismatch").into());
            }
            Ok(())
        }
        _ => {
            if got != expected {
                return Err(format!("header {member_name} value {got:?} != {expected:?}").into());
            }
            Ok(())
        }
    }
}

fn strict_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

struct FormSlot<'a> {
    name: &'a str,
    target: ShapeId,
    format: Option<TimestampFormat>,
}

fn form_expectation(
    service: &ServiceIr,
    slot: &FormSlot<'_>,
    value: &Value,
) -> TestResult<super::form::ScalarExpectation> {
    let target = service.shape(slot.target)?;
    match &target.kind {
        ShapeKind::String | ShapeKind::Enum => Ok(super::form::ScalarExpectation::Text(
            text_value(&target, value)?,
        )),
        ShapeKind::Boolean => Ok(super::form::ScalarExpectation::Text(
            if bool_value(&target, value)? {
                "true".to_owned()
            } else {
                "false".to_owned()
            },
        )),
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Ok(super::form::ScalarExpectation::Integer(int_value(
            &target, value,
        )?)),
        ShapeKind::Float => Ok(super::form::ScalarExpectation::Number(f64::from(
            float32_value(&target, value)?,
        ))),
        ShapeKind::Double => Ok(super::form::ScalarExpectation::Number(float64_value(
            &target, value,
        )?)),
        ShapeKind::Blob => Ok(super::form::ScalarExpectation::Bytes(bytes_value(
            &target, value,
        )?)),
        ShapeKind::Timestamp => Ok(super::form::ScalarExpectation::Text(timestamp_text(
            time_value(&target, value)?,
            slot.format,
            &target,
            Format::DateTime,
        )?)),
        ShapeKind::Unit => Err(format!("unit value in form slot {}", slot.name).into()),
        _ => Err(format!("unsupported form scalar target {}", target.name).into()),
    }
}
