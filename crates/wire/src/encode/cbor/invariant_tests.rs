use super::encode_root;
use crate::encode::EncodeError;
use crate::ir::{
    Binding, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern,
};
use http::Method;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{FieldId, Value};
type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn plain(name: &str, kind: ShapeKind) -> ShapeIr {
    ShapeIr {
        name: name.into(),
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

fn member(field: u32, name: &str, target: u32) -> TestResult<MemberIr> {
    Ok(MemberIr {
        field: FieldId::new(field)?,
        target: ShapeId::new(target),
        name: name.into(),
        json_name: None,
        xml_name: None,
        query_name: None,
        binding: Binding::Document,
        xml_namespace: None,
        default: None,
        timestamp_format: None,
        xml_flattened: false,
        xml_attribute: false,
        host_label: false,
        streaming: false,
        required: false,
        client_optional: false,
        idempotency_token: false,
        always_emitted: false,
    })
}

fn service(name: &str, kind: ShapeKind) -> TestResult<ServiceIr> {
    let mut input = plain("Input", ShapeKind::Structure);
    input.members = Box::new([member(1, name, 0)?]);
    let operation = OperationIr {
        name: "Op".into(),
        input: ShapeId::new(1),
        output: ShapeId::new(1),
        method: Method::POST,
        uri: UriPattern::default(),
        success_code: 200,
        host_prefix: Box::default(),
        http_bound: false,
        checksum_required: false,
        s3_unwrapped_xml_output: false,
        request_compression_gzip: false,
        errors: Box::default(),
    };
    Ok(ServiceIr {
        name: "test".into(),
        protocol: RuntimeProtocol::RpcV2Cbor,
        version: "2010-05-08".into(),
        target_prefix: "".into(),
        sdk_id: None,
        legacy: false,
        signing_name: None,
        endpoint_prefix: None,
        xml_namespace: None,
        aws_query_compatible: false,
        no_error_wrapping: false,
        operations: vec![operation].into_boxed_slice(),
        shapes: Box::new([plain("Scalar", kind), input]),
    })
}

fn run(kind: ShapeKind, name: &str, value: Value) -> TestResult<Vec<u8>> {
    let model = service(name, kind)?;
    let op = model.operation("Op").ok_or("missing operation")?;
    let (_, field) = model
        .shape(op.input)?
        .member_by_name(name)
        .ok_or("missing field")?;
    let mut out = Vec::new();
    encode_root(&model, op, &[(field, &value)], &mut out)?;
    Ok(out)
}

#[test]
fn boolean_root_maps() -> TestResult<()> {
    for (flag, byte) in [(false, 0xf4), (true, 0xf5)] {
        assert_eq!(
            run(ShapeKind::Boolean, "flag", Value::Bool(flag))?,
            [0xbf, 0x64, b'f', b'l', b'a', b'g', byte, 0xff]
        );
    }
    Ok(())
}

#[test]
fn string_root_uses_utf8_byte_lengths() -> TestResult<()> {
    for (text, bytes) in [("hi", b"hi"), ("é", b"\xc3\xa9")] {
        let mut expected = b"\xbfdnameb".to_vec();
        expected.extend_from_slice(bytes);
        expected.push(0xff);
        assert_eq!(
            run(ShapeKind::String, "name", Value::Text(text.into()))?,
            expected
        );
    }
    Ok(())
}

#[test]
fn integer_root_uses_compact_signed_values() -> TestResult<()> {
    for (number, expected) in [
        (300, b"\xbf\x61n\x19\x01\x2c\xff".as_slice()),
        (-1, b"\xbf\x61n\x20\xff"),
    ] {
        assert_eq!(run(ShapeKind::Integer, "n", Value::Int(number))?, expected);
    }
    Ok(())
}

#[test]
fn invalid_integer_leaves_only_prefix_and_key() -> TestResult<()> {
    let model = service("n", ShapeKind::Integer)?;
    let op = model.operation("Op").ok_or("missing operation")?;
    let field = model.shape(op.input)?.member(0).ok_or("missing field")?;
    for value in [
        Value::Bool(true),
        Value::Int(i64::MAX),
        Value::Int(i64::MIN),
    ] {
        let mut out = vec![0x01];
        let result = encode_root(&model, op, &[(field, &value)], &mut out);
        assert!(matches!(result, Err(EncodeError::Invalid(label)) if label == "Scalar"));
        assert_eq!(out, [0x01, 0xbf, 0x61, b'n']);
    }
    Ok(())
}
