use std::collections::BTreeMap;

use http::Method;
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{FieldId, Float, Key, Time, Value};

use super::encode_root;
use crate::encode::{EncodeError, UNKNOWN_MEMBER, members};
use crate::ir::{
    Binding, ElementIr, ListIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr,
    ShapeKind, UriPattern,
};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

const STRING: u32 = 0;
const INTEGER: u32 = 1;
const FLOAT: u32 = 2;
const DOUBLE: u32 = 3;
const BOOLEAN: u32 = 4;
const BLOB: u32 = 5;
const TIMESTAMP: u32 = 6;
const NAMES: u32 = 7;
const ITEMS: u32 = 8;
const ATTRS: u32 = 9;
const LEAF: u32 = 10;
const LEAVES: u32 = 11;
const CHOICE: u32 = 12;
const TAGS: u32 = 13;
const NODE: u32 = 14;
const INPUT: u32 = 15;
const HEAD: &str = "Action=Op&Version=2010-05-08";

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

fn flattened(base: MemberIr) -> MemberIr {
    MemberIr {
        xml_flattened: true,
        ..base
    }
}

fn composite(name: &str, kind: ShapeKind, members: Vec<MemberIr>) -> ShapeIr {
    ShapeIr {
        members: members.into_boxed_slice(),
        ..plain(name, kind)
    }
}

fn element(target: u32, xml_name: Option<&str>) -> ElementIr {
    ElementIr {
        target: ShapeId::new(target),
        xml_name: xml_name.map(Into::into),
        xml_namespace: None,
        timestamp_format: None,
    }
}

fn list(name: &str, element: ElementIr) -> ShapeIr {
    let sparse = false;
    plain(name, ShapeKind::List(Box::new(ListIr { element, sparse })))
}

fn map(name: &str, key: ElementIr, value: ElementIr) -> ShapeIr {
    let sparse = false;
    plain(name, ShapeKind::Map(Box::new(MapIr { key, value, sparse })))
}

fn input() -> TestResult<ShapeIr> {
    let members = vec![
        member(1, "Text", STRING)?,
        member(2, "Count", INTEGER)?,
        member(3, "Ratio", FLOAT)?,
        member(4, "Flag", BOOLEAN)?,
        member(5, "Data", BLOB)?,
        member(6, "When", TIMESTAMP)?,
        member(7, "Names", NAMES)?,
        member(8, "Items", ITEMS)?,
        flattened(member(9, "Flat", NAMES)?),
        member(10, "Attrs", ATTRS)?,
        flattened(member(11, "FlatTags", TAGS)?),
        member(12, "Leaves", LEAVES)?,
        member(13, "Choice", CHOICE)?,
        MemberIr {
            timestamp_format: Some(TimestampFormat::EpochSeconds),
            ..member(14, "Epoch", TIMESTAMP)?
        },
        MemberIr {
            query_name: Some("Filter".into()),
            ..member(15, "Filters", LEAVES)?
        },
        member(16, "Leaf", LEAF)?,
        member(17, "Big", DOUBLE)?,
        member(18, "Node", NODE)?,
    ];
    Ok(composite("OpInput", ShapeKind::Structure, members))
}

fn shapes() -> TestResult<Vec<ShapeIr>> {
    let leaf = vec![member(1, "Name", STRING)?, member(2, "Count", INTEGER)?];
    let choice = vec![
        member(1, "Leaf", LEAF)?,
        member(2, "Names", NAMES)?,
        member(3, "Text", STRING)?,
    ];
    Ok(vec![
        plain("string", ShapeKind::String),
        plain("integer", ShapeKind::Integer),
        plain("float", ShapeKind::Float),
        plain("double", ShapeKind::Double),
        plain("boolean", ShapeKind::Boolean),
        plain("blob", ShapeKind::Blob),
        plain("timestamp", ShapeKind::Timestamp),
        list("Names", element(STRING, None)),
        list("Items", element(STRING, Some("Item"))),
        map(
            "Attrs",
            element(STRING, Some("Name")),
            element(STRING, Some("Value")),
        ),
        composite("Leaf", ShapeKind::Structure, leaf),
        list("Leaves", element(LEAF, None)),
        composite("Choice", ShapeKind::Union, choice),
        map("Tags", element(STRING, None), element(STRING, None)),
        composite("Node", ShapeKind::Structure, vec![member(1, "Next", NODE)?]),
        input()?,
    ])
}

fn service(protocol: RuntimeProtocol) -> TestResult<ServiceIr> {
    let operation = OperationIr {
        name: "Op".into(),
        input: ShapeId::new(INPUT),
        output: ShapeId::new(INPUT),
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
        protocol,
        version: "2010-05-08".into(),
        target_prefix: "".into(),
        sdk_id: None,
        legacy: true,
        signing_name: None,
        endpoint_prefix: None,
        xml_namespace: None,
        aws_query_compatible: false,
        no_error_wrapping: false,
        operations: vec![operation].into_boxed_slice(),
        shapes: shapes()?.into_boxed_slice(),
    })
}

fn record(fields: Vec<(u32, Value)>) -> TestResult<Value> {
    let mut entries = BTreeMap::new();
    for (field, value) in fields {
        entries.insert(Key::Field(FieldId::new(field)?), value);
    }
    Ok(Value::Map(entries))
}

fn named(entries: &[(&str, &str)]) -> Value {
    Value::Map(
        entries
            .iter()
            .map(|(key, value)| (Key::Name((*key).into()), text(value)))
            .collect(),
    )
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn texts(values: &[&str]) -> Value {
    Value::List(values.iter().map(|value| text(value)).collect())
}

fn encode(protocol: RuntimeProtocol, fields: Vec<(u32, Value)>) -> TestResult<String> {
    let service = service(protocol)?;
    let operation = service.operation("Op").ok_or("missing operation")?;
    let shape = service.shape(operation.input)?;
    let Value::Map(entries) = record(fields)? else {
        return Err("record is not a map".into());
    };
    let present = members(shape, &entries, UNKNOWN_MEMBER)?;
    let mut out = Vec::new();
    encode_root(&service, operation, &present, &mut out)?;
    Ok(String::from_utf8(out)?)
}

fn rejected(fields: Vec<(u32, Value)>) -> TestResult<String> {
    let error = match encode(RuntimeProtocol::AwsQuery, fields) {
        Ok(body) => return Err(format!("unexpected body {body}").into()),
        Err(error) => error,
    };
    invalid_message(error)
}

fn invalid_message(error: Box<dyn std::error::Error>) -> TestResult<String> {
    match error.downcast::<EncodeError>() {
        Ok(resolved_error) => match *resolved_error {
            EncodeError::Invalid(message) => Ok(message),
            other => Err(Box::new(other)),
        },
        Err(other) => Err(other),
    }
}

fn same(actual: &str, tail: &str) -> TestResult<()> {
    let expected = format!("{HEAD}{tail}");
    if actual == expected {
        Ok(())
    } else {
        Err(format!("actual:   {actual}\nexpected: {expected}").into())
    }
}

#[test]
fn scalars_are_escaped_and_formatted_like_the_query_writer() -> TestResult<()> {
    let body = encode(
        RuntimeProtocol::AwsQuery,
        vec![
            (1, text("a b/+~\u{e9}")),
            (2, Value::Int(-5)),
            (3, Value::Float(Float::new(f64::from(0.1_f32)))),
            (4, Value::Bool(true)),
            (5, Value::Bytes(vec![1, 2])),
            (6, Value::Time(Time::new(1_577_836_800, 0)?)),
            (14, Value::Time(Time::new(1_577_836_800, 0)?)),
            (17, Value::Float(Float::new(2.5))),
        ],
    )?;
    same(
        &body,
        "&Text=a%20b%2F%2B~%C3%A9&Count=-5&Ratio=0.10000000149011612&Flag=true&Data=AQI%3D\
         &When=2020-01-01T00%3A00%3A00Z&Epoch=1577836800&Big=2.5",
    )
}

#[test]
fn aws_query_lists_use_member_names_and_keep_empty_lists() -> TestResult<()> {
    let leaf = record(vec![(1, text("n")), (2, Value::Int(2))])?;
    let body = encode(
        RuntimeProtocol::AwsQuery,
        vec![
            (7, texts(&["a", "b"])),
            (8, texts(&["x"])),
            (9, texts(&["f"])),
            (12, Value::List(vec![leaf])),
        ],
    )?;
    same(
        &body,
        "&Names.member.1=a&Names.member.2=b&Items.Item.1=x&Flat.1=f\
         &Leaves.member.1.Name=n&Leaves.member.1.Count=2",
    )?;
    let empty = encode(
        RuntimeProtocol::AwsQuery,
        vec![(7, texts(&[])), (9, texts(&[]))],
    )?;
    same(&empty, "&Names=&Flat=")
}

#[test]
fn aws_query_maps_number_entries_and_name_keys() -> TestResult<()> {
    let body = encode(
        RuntimeProtocol::AwsQuery,
        vec![
            (10, named(&[("k", "v"), ("k 2", "v2")])),
            (11, named(&[("a", "b")])),
            (16, record(vec![(1, text("n"))])?),
        ],
    )?;
    same(
        &body,
        "&Attrs.entry.1.Name=k&Attrs.entry.1.Value=v&Attrs.entry.2.Name=k%202\
         &Attrs.entry.2.Value=v2&FlatTags.1.key=a&FlatTags.1.value=b&Leaf.Name=n",
    )?;
    let empty = encode(RuntimeProtocol::AwsQuery, vec![(10, named(&[]))])?;
    same(&empty, "")
}

#[test]
fn unions_repeat_the_member_name_and_drop_the_variant_name() -> TestResult<()> {
    let leaf = record(vec![(1, text("n"))])?;
    let structure = encode(
        RuntimeProtocol::AwsQuery,
        vec![(13, record(vec![(1, leaf)])?)],
    )?;
    same(&structure, "&Choice.Choice.Name=n")?;
    let listed = encode(
        RuntimeProtocol::AwsQuery,
        vec![(13, record(vec![(2, texts(&["a"]))])?)],
    )?;
    same(&listed, "&Choice.Choice.member.1=a")?;
    let scalar = encode(
        RuntimeProtocol::AwsQuery,
        vec![(13, record(vec![(3, text("t"))])?)],
    )?;
    same(&scalar, "&Choice.Choice=t")
}

#[test]
fn ec2_query_flattens_collections_and_omits_empty_lists() -> TestResult<()> {
    let leaf = record(vec![(1, text("n")), (2, Value::Int(1))])?;
    let body = encode(
        RuntimeProtocol::Ec2Query,
        vec![
            (7, texts(&["a"])),
            (8, texts(&[])),
            (10, named(&[("k", "v")])),
            (15, Value::List(vec![leaf])),
        ],
    )?;
    same(
        &body,
        "&Names.1=a&Attrs.1.key=k&Attrs.1.value=v&Filter.1.Name=n&Filter.1.Count=1",
    )
}

#[test]
fn wrong_types_and_runaway_nesting_are_rejected() -> TestResult<()> {
    let mistyped = rejected(vec![(2, text("five"))])?;
    if mistyped != "integer" {
        return Err(format!("unexpected message {mistyped}").into());
    }
    let mut node = record(Vec::new())?;
    for _ in 0..40 {
        node = record(vec![(1, node)])?;
    }
    let deep = rejected(vec![(18, node)])?;
    if deep != super::super::DEPTH {
        return Err(format!("unexpected message {deep}").into());
    }
    Ok(())
}
