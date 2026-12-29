#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate encode errors with `?`"
)]

use std::collections::BTreeMap;

use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{Float, Key, Time, Value};
use serde_json::{Value as Json, json};

use super::{encode_payload, encode_root};
use crate::Services;
use crate::encode::{self, EncodeError};
use crate::ir::{MemberIr, ServiceIr, ShapeKind};

static CATALOG: std::sync::LazyLock<Result<Vec<u8>, String>> = std::sync::LazyLock::new(|| {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    std::fs::read(path).map_err(|error| error.to_string())
});

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn services() -> TestResult<Services<'static>> {
    let bytes = CATALOG.as_ref().map_err(String::as_str)?;
    Ok(Services::new(Catalog::open(bytes)?)?)
}

fn encode_fields(
    service: &ServiceIr,
    operation_name: &str,
    fields: &[(&str, Value)],
) -> TestResult<Vec<u8>> {
    let operation = service
        .operation(operation_name)
        .ok_or("operation missing")?;
    let input = service.shape(operation.input)?;
    let values = fields
        .iter()
        .map(|(name, value)| {
            let (_, member) = input.member_by_name(name).ok_or("input member missing")?;
            Ok((Key::Field(member.field), value.clone()))
        })
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    let members = encode::members(input, &values, encode::UNKNOWN_MEMBER)?;
    let mut out = Vec::new();
    encode_root(service, operation, &members, &mut out)?;
    Ok(out)
}

fn json_bytes(bytes: &[u8]) -> TestResult<Json> {
    Ok(serde_json::from_slice(bytes)?)
}

fn document_member(service: &ServiceIr) -> TestResult<&MemberIr> {
    service
        .shapes
        .iter()
        .flat_map(|shape| shape.members.iter())
        .find(|member| {
            service
                .shape(member.target)
                .is_ok_and(|shape| matches!(&shape.kind, ShapeKind::Document))
        })
        .ok_or_else(|| "document member missing".into())
}

fn root_text_member(service: &ServiceIr) -> TestResult<(&crate::ir::OperationIr, &MemberIr)> {
    service
        .operations
        .iter()
        .find_map(|operation| {
            let input = service.shape(operation.input).ok()?;
            input.members.iter().find_map(|member| {
                let shape = service.shape(member.target).ok()?;
                (member.binding == crate::ir::Binding::Document
                    && matches!(&shape.kind, ShapeKind::String | ShapeKind::Enum))
                .then_some((operation, member))
            })
        })
        .ok_or_else(|| "restJson document string member missing".into())
}

#[test]
fn aws_json_scalars_match_smithy_wire_forms() -> TestResult<()> {
    let services = services()?;
    let service = services.get("dynamodb")?;
    for (name, value, expected) in [
        ("float", Value::Float(Float::new(f64::from(0.1_f32))), "0.1"),
        ("double", Value::Float(Float::new(2.5)), "2.5"),
        ("timestamp", Value::Time(Time::new(1, 250_000_000)?), "1.25"),
        ("blob", Value::Bytes(b"hi".to_vec()), "\"aGk=\""),
    ] {
        let shape = service
            .shapes
            .iter()
            .find(|shape| shape.name.as_ref() == name)
            .ok_or("prelude shape missing")?;
        let mut out = Vec::new();
        super::write_value(service, shape, None, &value, &mut out, 0)?;
        if out != expected.as_bytes() {
            return Err(format!(
                "unexpected {name} encoding: {}",
                String::from_utf8_lossy(&out)
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn sparse_lists_emit_null_and_dense_lists_reject_it() -> TestResult<()> {
    let services = services()?;
    let service = services.get("connectcases")?;
    let sparse = service
        .shapes
        .iter()
        .find(|shape| matches!(&shape.kind, ShapeKind::List(list) if list.sparse))
        .ok_or("sparse list shape missing")?;
    let mut out = Vec::new();
    super::write_value(
        service,
        sparse,
        None,
        &Value::List(vec![Value::Null]),
        &mut out,
        0,
    )?;
    if out != b"[null]" {
        return Err(format!(
            "unexpected sparse list encoding: {}",
            String::from_utf8_lossy(&out)
        )
        .into());
    }
    let dense_service = services.get("lambda")?;
    let dense = dense_service
        .shapes
        .iter()
        .find_map(|shape| match &shape.kind {
            ShapeKind::List(list) if !list.sparse => Some((shape, list.element.target)),
            _ => None,
        })
        .ok_or("dense list shape missing")?;
    let element = dense_service.shape(dense.1)?;
    match super::write_value(
        dense_service,
        dense.0,
        None,
        &Value::List(vec![Value::Null]),
        &mut Vec::new(),
        0,
    ) {
        Err(EncodeError::Invalid(message)) if message == element.name.as_ref() => {}
        Err(error) => return Err(format!("unexpected dense list error: {error}").into()),
        Ok(()) => return Err("dense list accepted null".into()),
    }
    Ok(())
}

#[test]
fn aws_json_encodes_catalog_map_and_union_shapes() -> TestResult<()> {
    let services = services()?;
    let service = services.get("dynamodb")?;
    if !matches!(
        service.protocol,
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11
    ) {
        return Err("DynamoDB is not an AWS JSON service".into());
    }
    let operation = service.operation("PutItem").ok_or("PutItem missing")?;
    let input = service.shape(operation.input)?;
    let (_, item) = input.member_by_name("Item").ok_or("Item missing")?;
    let map_shape = service.shape(item.target)?;
    let ShapeKind::Map(map) = &map_shape.kind else {
        return Err("Item is not a map".into());
    };
    let value_shape = service.shape(map.value.target)?;
    let ShapeKind::Union = &value_shape.kind else {
        return Err("Item values are not unions".into());
    };
    let (_, string_variant) = value_shape.member_by_name("S").ok_or("S variant missing")?;
    let variant = Value::Map(BTreeMap::from([(
        Key::Field(string_variant.field),
        Value::Text("value\n\"quoted\"".into()),
    )]));
    let item_value = Value::Map(BTreeMap::from([(Key::Name("pk".into()), variant)]));
    let encoded = encode_fields(
        service,
        "PutItem",
        &[
            ("Item", item_value),
            ("TableName", Value::Text("inventory".into())),
        ],
    )?;
    if json_bytes(&encoded)?
        != json!({"TableName": "inventory", "Item": {"pk": {"S": "value\n\"quoted\""}}})
    {
        return Err(format!(
            "unexpected AWS JSON body: {}",
            String::from_utf8_lossy(&encoded)
        )
        .into());
    }
    Ok(())
}

#[test]
fn rest_json_uses_json_names_and_serializes_document_payloads() -> TestResult<()> {
    let services = services()?;
    let service = services.get("bedrock-agentcore-control")?;
    let lambda = services.get("lambda")?;
    if lambda.protocol != RuntimeProtocol::RestJson1 {
        return Err("lambda is not restJson1".into());
    }
    let member = document_member(service)?;
    let value = Value::Map(BTreeMap::from([
        (
            Key::Name("array".into()),
            Value::List(vec![Value::Int(1), Value::Null]),
        ),
        (Key::Name("text".into()), Value::Text("a\t\u{0001}b".into())),
    ]));
    let mut out = Vec::new();
    encode_payload(service, member, &value, &mut out)?;
    if json_bytes(&out)? != json!({"array": [1, null], "text": "a\t\u{0001}b"}) {
        return Err("document payload did not preserve its JSON values".into());
    }
    let (operation, member) = root_text_member(lambda)?;
    let mut body = Vec::new();
    encode_root(
        lambda,
        operation,
        &[(member, &Value::Text("body".into()))],
        &mut body,
    )?;
    let parsed = json_bytes(&body)?;
    let expected = json!({ (member.json_name()): "body" });
    if parsed != expected {
        return Err(format!("unexpected REST JSON body: {parsed}").into());
    }
    Ok(())
}

#[test]
fn document_depth_and_invalid_document_values_are_typed_errors() -> TestResult<()> {
    let services = services()?;
    let service = services.get("bedrock-agentcore-control")?;
    let member = document_member(service)?;
    let mut value = Value::Null;
    for _ in 0..34 {
        value = Value::List(vec![value]);
    }
    let mut out = Vec::new();
    match encode_payload(service, member, &value, &mut out) {
        Err(EncodeError::Invalid(message))
            if message == "input nesting exceeds record depth limit" => {}
        Err(error) => return Err(format!("unexpected depth error: {error}").into()),
        Ok(()) => return Err("deep document was accepted".into()),
    }
    match encode_payload(service, member, &Value::Bytes(vec![1]), &mut out) {
        Err(EncodeError::Invalid(message))
            if message == "document cannot contain bytes or time" => {}
        Err(error) => return Err(format!("unexpected document error: {error}").into()),
        Ok(()) => return Err("document bytes were accepted".into()),
    }
    Ok(())
}

#[test]
fn blob_encoding_writes_exact_base64_json_strings() -> TestResult<()> {
    let services = services()?;
    let service = services.get("lambda")?;
    let target = crate::ir::ShapeIr {
        name: "TestBlob".into(),
        kind: ShapeKind::Blob,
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
    };
    for (input, expected) in [
        (vec![], "\"\""),
        (vec![0, 255], "\"AP8=\""),
        (vec![251, 255], "\"+/8=\""),
    ] {
        let mut out = Vec::new();
        super::write_value(service, &target, None, &Value::Bytes(input), &mut out, 0)?;
        assert_eq!(std::str::from_utf8(&out)?, expected);
    }
    Ok(())
}
