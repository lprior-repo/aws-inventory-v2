use super::{TestResult, wire};
use inventory_core::catalog::CatalogKey;
use inventory_core::record::{Key, ListRef, Record, Value, encode_list};
use std::collections::BTreeMap;

pub(super) fn service(count: u32, input_members: Vec<Value>) -> TestResult<Value> {
    let shapes = vec![shape("Input", input_members)?, output()?];
    let operations = (0..count).map(operation).collect::<TestResult<Vec<_>>>()?;
    service_with_shapes(shapes, operations)
}

pub(super) fn encoded_tag_service() -> TestResult<Value> {
    let map = catalog_map([
        (CatalogKey::Name, Value::Text("TagMap".into())),
        (CatalogKey::Kind, Value::Int(17)),
        (CatalogKey::MapKey, Value::Int(-3)),
        (CatalogKey::MapValue, Value::Int(-3)),
    ])?;
    let shapes = vec![
        shape("Input", Vec::new())?,
        output()?,
        shape("TagOutput", vec![member(4, 3)?])?,
        map,
    ];
    let Value::Map(mut tag_operation) = operation(1)? else {
        return Err("tag operation map absent".into());
    };
    tag_operation.insert(Key::Field(CatalogKey::Output.field()?), Value::Int(2));
    let service = service_with_shapes(shapes, vec![operation(0)?, Value::Map(tag_operation)])?;
    Ok(Value::Bytes(Record::encode(&service)?.into_bytes()))
}

fn service_with_shapes(shapes: Vec<Value>, operations: Vec<Value>) -> TestResult<Value> {
    let bytes = encode_list(&shapes)?;
    let offsets = ListRef::from_bytes(&bytes)?
        .encoded_item_offsets()?
        .iter()
        .flat_map(|offset| offset.to_be_bytes())
        .collect();
    catalog_map([
        (CatalogKey::Name, Value::Text("example".into())),
        (CatalogKey::ApiVersion, Value::Text("1".into())),
        (CatalogKey::ServiceShape, Value::Text("n#example".into())),
        (
            CatalogKey::Protocols,
            Value::List(vec![Value::Text("aws.protocols#restJson1".into())]),
        ),
        (CatalogKey::Operations, Value::List(operations)),
        (CatalogKey::Shapes, Value::List(shapes)),
        (CatalogKey::ShapeOffsets, Value::Bytes(offsets)),
        (CatalogKey::Resources, Value::List(Vec::new())),
    ])
}

fn shape(name: &str, members: Vec<Value>) -> TestResult<Value> {
    catalog_map([
        (CatalogKey::Name, Value::Text(name.into())),
        (CatalogKey::Kind, Value::Int(14)),
        (CatalogKey::Members, Value::List(members)),
    ])
}

fn output() -> TestResult<Value> {
    let members = (1_i64..=6)
        .zip([-2, -7, -9, -3, -1, -12])
        .map(|(id, target)| member(id, target))
        .collect::<TestResult<Vec<_>>>()?;
    shape("Output", members)
}

fn member(id: i64, target: i64) -> TestResult<Value> {
    catalog_map([
        (CatalogKey::MemberId, Value::Int(id)),
        (CatalogKey::MemberTarget, Value::Int(target)),
        (CatalogKey::MemberRequired, Value::Bool(false)),
    ])
}

pub(super) fn reference_inputs() -> TestResult<Vec<Value>> {
    Ok(vec![member(2, -3)?, member(3, -3)?])
}

fn operation(index: u32) -> TestResult<Value> {
    catalog_map([
        (CatalogKey::Name, Value::Text(format!("ListThings{index}"))),
        (CatalogKey::Flags, Value::Int(31)),
        (CatalogKey::Input, Value::Int(0)),
        (CatalogKey::Output, Value::Int(1)),
    ])
}

pub(super) fn plan(index: u32) -> TestResult<Value> {
    wire([
        (1, Value::Text("example".into())),
        (2, Value::Text(format!("ListThings{index}"))),
        (3, Value::Text(format!("AWS::Example::Kind{index}"))),
        (4, Value::Int(0)),
        (5, wire([(1, Value::Int(0))])?),
        (
            6,
            wire([(1, Value::Int(0)), (2, Value::List(vec![Value::Int(4)]))])?,
        ),
        (7, Value::List(Vec::new())),
        (8, pagination()?),
        (9, Value::List(Vec::new())),
        (10, endpoint()?),
        (11, review()?),
        (12, wire([(1, Value::Int(0))])?),
        (13, Value::Int(5)),
    ])
}

fn pagination() -> TestResult<Value> {
    wire([
        (1, wire([(1, Value::Int(0))])?),
        (2, Value::List(Vec::new())),
    ])
}

pub(super) fn decision(index: u32) -> TestResult<Value> {
    wire([
        (1, Value::Text("example".into())),
        (2, Value::Text(format!("ListThings{index}"))),
        (3, Value::Int(0)),
    ])
}

fn endpoint() -> TestResult<Value> {
    wire([
        (1, Value::Text("https://example.invalid".into())),
        (2, Value::Text("us-east-1".into())),
        (3, Value::Text("example".into())),
        (4, Value::Int(0)),
        (5, Value::Int(0)),
        (7, Value::Int(0)),
        (8, Value::Int(0)),
    ])
}

pub(super) fn references() -> TestResult<Vec<Value>> {
    [(2_i64, "references"), (3, "depends-on")]
        .into_iter()
        .map(|(source, relation)| {
            wire([
                (1, Value::Text("AWS::Example::Kind0".into())),
                (2, Value::List(vec![Value::Int(source)])),
                (3, Value::Text("AWS::Example::Kind0".into())),
                (4, Value::List(vec![Value::Int(4)])),
                (5, Value::Text(relation.into())),
                (6, Value::Int(0)),
                (7, Value::Int(1)),
                (
                    8,
                    wire([
                        (1, Value::Int(1)),
                        (2, Value::Text("aws".into())),
                        (3, Value::Text("example".into())),
                        (4, Value::Text("thing/".into())),
                        (5, Value::Int(0)),
                    ])?,
                ),
                (10, Value::Int(1)),
            ])
        })
        .collect()
}

fn review() -> TestResult<Value> {
    wire([
        (1, Value::Text("synthetic PostgreSQL fixture".into())),
        (2, Value::Text("reviewer".into())),
        (3, Value::Text("2026-01-01".into())),
        (4, Value::Text("fixture".into())),
        (5, Value::Int(0)),
        (6, Value::Int(0)),
        (7, Value::Int(0)),
        (8, Value::Int(0)),
    ])
}

fn catalog_map(fields: impl IntoIterator<Item = (CatalogKey, Value)>) -> TestResult<Value> {
    fields
        .into_iter()
        .map(|(field, value)| Ok((Key::Field(field.field()?), value)))
        .collect::<TestResult<BTreeMap<_, _>>>()
        .map(Value::Map)
}

pub(super) fn encoded_service(count: u32, input_members: Vec<Value>) -> TestResult<Value> {
    Ok(Value::Bytes(
        Record::encode(&service(count, input_members)?)?.into_bytes(),
    ))
}
