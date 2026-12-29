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

use http::{HeaderName, Method};
use inventory_core::catalog::TimestampFormat;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::FieldId;

use super::TestResult;
use crate::ir::{
    Binding, ElementIr, ListIr, MapIr, MemberIr, OperationIr, ServiceIr, ShapeId, ShapeIr,
    ShapeKind, UriPattern,
};

const UNIT: u32 = 0;
const STRING: u32 = 1;
const BOOLEAN: u32 = 2;
const BYTE: u32 = 3;
const SHORT: u32 = 4;
const INTEGER: u32 = 5;
const LONG: u32 = 6;
const FLOAT: u32 = 7;
const DOUBLE: u32 = 8;
const BLOB: u32 = 9;
const TIMESTAMP: u32 = 10;
const MODE: u32 = 11;
const LEVEL: u32 = 12;
const EPOCH: u32 = 13;
const DOCUMENT: u32 = 14;
const BIG: u32 = 15;
const NAMES: u32 = 16;
const ITEMS: u32 = 17;
const TAGS: u32 = 18;
const CUSTOM: u32 = 19;
const STAMPS: u32 = 20;
const LEAF: u32 = 21;
const CHOICE: u32 = 22;
const NODE: u32 = 23;
const SCALARS: u32 = 24;
const OUTPUT: u32 = 25;
const HOLDER: u32 = 26;
const EMPTY: u32 = 27;
const UNWRAPPED: u32 = 28;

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

fn named(xml_name: &str, base: MemberIr) -> MemberIr {
    MemberIr {
        xml_name: Some(xml_name.into()),
        ..base
    }
}

fn emitted(base: MemberIr) -> MemberIr {
    MemberIr {
        always_emitted: true,
        ..base
    }
}

fn flattened(base: MemberIr) -> MemberIr {
    MemberIr {
        xml_flattened: true,
        ..base
    }
}

fn attribute(base: MemberIr) -> MemberIr {
    MemberIr {
        xml_attribute: true,
        ..base
    }
}

fn bound(binding: Binding, base: MemberIr) -> MemberIr {
    MemberIr { binding, ..base }
}

fn timed(format: TimestampFormat, base: MemberIr) -> MemberIr {
    MemberIr {
        timestamp_format: Some(format),
        ..base
    }
}

fn order<'a>(
    members: &'a [MemberIr],
    key: impl Fn(&'a MemberIr) -> &'a str,
) -> TestResult<Box<[u32]>> {
    let mut keyed = Vec::new();
    for (position, member) in members.iter().enumerate() {
        keyed.push((key(member), u32::try_from(position)?));
    }
    keyed.sort_unstable();
    Ok(keyed.into_iter().map(|(_, position)| position).collect())
}

fn composite(name: &str, kind: ShapeKind, members: Vec<MemberIr>) -> TestResult<ShapeIr> {
    let by_name = order(&members, |member| member.name.as_ref())?;
    let by_json_name = order(&members, MemberIr::json_name)?;
    let by_xml_name = order(&members, MemberIr::xml_name)?;
    let mut always_emitted = Vec::new();
    for (position, member) in members.iter().enumerate() {
        if member.always_emitted {
            always_emitted.push(u32::try_from(position)?);
        }
    }
    Ok(ShapeIr {
        members: members.into_boxed_slice(),
        always_emitted: always_emitted.into_boxed_slice(),
        by_name,
        by_json_name,
        by_xml_name,
        ..plain(name, kind)
    })
}

fn element(target: u32, xml_name: Option<&str>, format: Option<TimestampFormat>) -> ElementIr {
    ElementIr {
        target: ShapeId::new(target),
        xml_name: xml_name.map(Into::into),
        xml_namespace: None,
        timestamp_format: format,
    }
}

fn list(name: &str, element: ElementIr) -> ShapeIr {
    plain(
        name,
        ShapeKind::List(Box::new(ListIr {
            element,
            sparse: false,
        })),
    )
}

fn map(name: &str, key: ElementIr, value: ElementIr) -> ShapeIr {
    plain(
        name,
        ShapeKind::Map(Box::new(MapIr {
            key,
            value,
            sparse: false,
        })),
    )
}

fn primitives() -> Vec<ShapeIr> {
    vec![
        plain("Unit", ShapeKind::Unit),
        plain("String", ShapeKind::String),
        plain("Boolean", ShapeKind::Boolean),
        plain("Byte", ShapeKind::Byte),
        plain("Short", ShapeKind::Short),
        plain("Integer", ShapeKind::Integer),
        plain("Long", ShapeKind::Long),
        plain("Float", ShapeKind::Float),
        plain("Double", ShapeKind::Double),
        plain("Blob", ShapeKind::Blob),
        plain("Timestamp", ShapeKind::Timestamp),
        plain("Mode", ShapeKind::Enum),
        plain("Level", ShapeKind::IntEnum),
        ShapeIr {
            timestamp_format: Some(TimestampFormat::EpochSeconds),
            ..plain("Epoch", ShapeKind::Timestamp)
        },
        plain("Document", ShapeKind::Document),
        plain("BigInteger", ShapeKind::BigInteger),
    ]
}

fn collections() -> Vec<ShapeIr> {
    let epoch = Some(TimestampFormat::EpochSeconds);
    vec![
        list("Names", element(STRING, None, None)),
        list("Items", element(LEAF, Some("item"), None)),
        map(
            "Tags",
            element(STRING, None, None),
            element(STRING, None, None),
        ),
        map(
            "Custom",
            element(STRING, Some("Attr"), None),
            element(INTEGER, Some("Val"), None),
        ),
        list("Stamps", element(TIMESTAMP, None, epoch)),
    ]
}

fn scalars() -> TestResult<ShapeIr> {
    let targets = [
        ("Text", STRING),
        ("Flag", BOOLEAN),
        ("Tiny", BYTE),
        ("Small", SHORT),
        ("Number", INTEGER),
        ("Big", LONG),
        ("Ratio", FLOAT),
        ("Precise", DOUBLE),
        ("Data", BLOB),
        ("When", TIMESTAMP),
        ("Mode", MODE),
        ("Level", LEVEL),
        ("Epoch", EPOCH),
        ("Nothing", UNIT),
    ];
    let mut members = Vec::new();
    for (field, (name, target)) in (1_u32..).zip(targets) {
        members.push(member(field, name, target)?);
    }
    members.push(timed(
        TimestampFormat::HttpDate,
        member(15, "Http", TIMESTAMP)?,
    ));
    members.push(timed(
        TimestampFormat::DateTime,
        member(16, "Local", EPOCH)?,
    ));
    composite("Scalars", ShapeKind::Structure, members)
}

fn output() -> TestResult<ShapeIr> {
    let header = Binding::Header(HeaderName::from_static("x-header"));
    let members = vec![
        member(201, "Scalars", SCALARS)?,
        member(202, "Names", NAMES)?,
        member(203, "Items", ITEMS)?,
        member(204, "Tags", TAGS)?,
        flattened(named("FlatName", member(205, "FlatNames", NAMES)?)),
        flattened(named("FlatTag", member(206, "FlatTags", CUSTOM)?)),
        attribute(named("id", member(207, "Id", STRING)?)),
        member(208, "Choice", CHOICE)?,
        member(209, "Leaf", LEAF)?,
        member(210, "Node", NODE)?,
        bound(header, member(211, "Header", STRING)?),
        named("renamedValue", member(212, "Renamed", INTEGER)?),
        member(213, "Doc", DOCUMENT)?,
        member(214, "Huge", BIG)?,
        member(215, "Custom", CUSTOM)?,
        member(216, "Stamps", STAMPS)?,
        attribute(named("version", member(217, "Version", INTEGER)?)),
    ];
    Ok(ShapeIr {
        xml_name: Some("Result".into()),
        ..composite("Output", ShapeKind::Structure, members)?
    })
}

fn structures() -> TestResult<Vec<ShapeIr>> {
    let header = Binding::Header(HeaderName::from_static("x-header"));
    let leaf = vec![
        member(101, "Name", STRING)?,
        emitted(member(102, "Count", INTEGER)?),
        emitted(member(103, "Kind", MODE)?),
    ];
    let choice = vec![
        member(111, "Text", STRING)?,
        member(112, "Leaf", LEAF)?,
        member(113, "Nested", CHOICE)?,
        member(114, "Nothing", UNIT)?,
    ];
    let node = vec![member(121, "Next", NODE)?, member(122, "Label", STRING)?];
    let holder = vec![
        bound(Binding::Payload, member(301, "Body", LEAF)?),
        bound(
            Binding::Payload,
            named("Picked", member(302, "Pick", CHOICE)?),
        ),
        bound(Binding::Payload, member(303, "Raw", STRING)?),
    ];
    let stamps = Binding::Header(HeaderName::from_static("x-stamps"));
    let empty = vec![
        bound(header, member(311, "Header", STRING)?),
        bound(stamps, member(312, "Stamps", STAMPS)?),
    ];
    let unwrapped = vec![member(321, "Location", MODE)?];
    Ok(vec![
        composite("Leaf", ShapeKind::Structure, leaf)?,
        composite("Choice", ShapeKind::Union, choice)?,
        composite("Node", ShapeKind::Structure, node)?,
        scalars()?,
        output()?,
        composite("Holder", ShapeKind::Structure, holder)?,
        composite("Empty", ShapeKind::Structure, empty)?,
        composite("Unwrapped", ShapeKind::Structure, unwrapped)?,
    ])
}

fn operation(name: &str, output: u32, unwrapped: bool) -> OperationIr {
    OperationIr {
        name: name.into(),
        input: ShapeId::new(UNIT),
        output: ShapeId::new(output),
        method: Method::GET,
        uri: UriPattern::default(),
        success_code: 200,
        host_prefix: Box::default(),
        http_bound: true,
        checksum_required: false,
        s3_unwrapped_xml_output: unwrapped,
        request_compression_gzip: false,
        errors: Box::default(),
    }
}

pub fn service(name: &str, protocol: RuntimeProtocol, legacy: bool) -> TestResult<ServiceIr> {
    let mut shapes = primitives();
    shapes.extend(collections());
    shapes.extend(structures()?);
    let operations = vec![
        operation("CreateSession", OUTPUT, false),
        operation("Everything", OUTPUT, false),
        operation("Headers", EMPTY, false),
        operation("Locate", UNWRAPPED, true),
        operation("Payload", HOLDER, false),
    ];
    Ok(ServiceIr {
        name: name.into(),
        protocol,
        version: "2020-01-01".into(),
        target_prefix: Box::default(),
        signing_name: None,
        endpoint_prefix: None,
        sdk_id: None,
        legacy,
        xml_namespace: None,
        aws_query_compatible: false,
        no_error_wrapping: false,
        operations: operations.into_boxed_slice(),
        shapes: shapes.into_boxed_slice(),
    })
}
