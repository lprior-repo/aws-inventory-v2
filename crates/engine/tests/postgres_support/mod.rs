mod model;

use inventory_core::catalog::{
    CATALOG_VERSION, CatalogKey,
    runtime::{RUNTIME_METADATA_VERSION, RuntimeCatalog, compiled_inputs_sha256},
};
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_engine::inventory::SchemaRegistry;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[allow(
    dead_code,
    reason = "shared fixture module compiled into separate test targets"
)]
pub fn registry(count: u32, first_table: Option<&str>) -> TestResult<(SchemaRegistry, Vec<u8>)> {
    seal(
        base(count, Vec::new())?,
        extension(count, first_table, model::plan)?,
    )
}

#[allow(dead_code, reason = "shared writer tag barrier test fixture")]
pub fn tag_registry() -> TestResult<SchemaRegistry> {
    let mut root = base(2, Vec::new())?;
    map_mut(&mut root)?.insert(
        Key::Field(CatalogKey::Services.field()?),
        Value::List(vec![model::encoded_tag_service()?]),
    );
    let mut ext = extension(2, None, |index| {
        let mut plan = model::plan(index)?;
        if index == 1 {
            let fields = map_mut(&mut plan)?;
            fields.insert(key(3)?, Value::Text("AWS::Example::Kind0".into()));
            fields.insert(
                key(6)?,
                wire([(1, Value::Int(2)), (2, Value::List(Vec::new()))])?,
            );
            fields.insert(key(19)?, Value::Int(2));
            fields.insert(
                key(12)?,
                wire([
                    (1, Value::Int(3)),
                    (
                        2,
                        Value::List(vec![wire([
                            (1, Value::Text("ListThings0".into())),
                            (2, Value::Null),
                        ])?]),
                    ),
                    (
                        4,
                        wire([(1, Value::Int(1)), (2, Value::List(vec![Value::Int(4)]))])?,
                    ),
                ])?,
            );
        }
        Ok(plan)
    })?;
    let tables = map_mut(&mut ext)?;
    tables.insert(key(3)?, values(1, |index| schema(index, None))?);
    tables.insert(key(5)?, values(1, coverage)?);
    seal(root, ext).map(|(registry, _)| registry)
}

#[allow(
    dead_code,
    reason = "shared fixture module compiled into separate test targets"
)]
pub fn branch_registry() -> TestResult<SchemaRegistry> {
    let extension = extension(1, None, |index| {
        let mut plan = model::plan(index)?;
        let branches = ["ACCOUNT", "RESOURCE"]
            .into_iter()
            .map(|name| {
                wire([
                    (1, Value::Text(name.to_owned())),
                    (2, Value::List(Vec::new())),
                    (3, Value::Int(0)),
                    (5, Value::Int(0)),
                ])
            })
            .collect::<TestResult<Vec<_>>>()?;
        let fields = map_mut(&mut plan)?;
        fields.insert(key(16)?, Value::List(branches));
        fields.insert(
            key(20)?,
            wire([
                (1, Value::List(vec![Value::List(vec![Value::Int(4)])])),
                (2, Value::List(Vec::new())),
                (3, Value::List(Vec::new())),
            ])?,
        );
        Ok(plan)
    })?;
    seal(base(1, Vec::new())?, extension).map(|(registry, _)| registry)
}

#[allow(
    dead_code,
    reason = "shared fixture module compiled into separate test targets"
)]
pub fn reference_registry() -> TestResult<SchemaRegistry> {
    reference_registry_for_kinds(1)
}

pub(super) fn reference_registry_for_kinds(count: u32) -> TestResult<SchemaRegistry> {
    if !matches!(count, 1 | 2) {
        return Err("reference fixture requires one or two kinds".into());
    }
    let mut extension = extension(count, None, model::plan)?;
    let mut references = model::references()?;
    if count == 2 {
        let kinds = Value::List(vec![
            Value::Text("AWS::Example::Kind0".into()),
            Value::Text("AWS::Example::Kind1".into()),
        ]);
        for reference in &mut references {
            map_mut(reference)?.insert(key(9)?, kinds.clone());
        }
    }
    map_mut(&mut extension)?.insert(key(4)?, Value::List(references));
    seal(base(count, model::reference_inputs()?)?, extension).map(|(registry, _)| registry)
}

fn seal(mut root: Value, mut extension: Value) -> TestResult<(SchemaRegistry, Vec<u8>)> {
    let models = Sha256::digest(Record::encode(&root)?.as_bytes());
    let encoded = Record::encode(&extension)?;
    let reviewed = compiled_inputs_sha256(encoded.root())?;
    let source = Sha256::digest(include_bytes!("mod.rs"));
    map_mut(&mut extension)?.insert(key(7)?, provenance(&models, &source, &reviewed)?);
    map_mut(&mut root)?.insert(key(60_000)?, extension);
    let bytes = Record::encode(&root)?.into_bytes();
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    Ok((
        SchemaRegistry::new(&bytes, runtime.schemas().to_vec())?,
        bytes,
    ))
}

fn base(count: u32, input_members: Vec<Value>) -> TestResult<Value> {
    let fields = [
        (CatalogKey::Format, Value::Int(CATALOG_VERSION)),
        (
            CatalogKey::ModelsCommit,
            Value::Text("synthetic-postgres-fixture".into()),
        ),
        (CatalogKey::FieldNames, Value::Bytes(b"ABCDEF".to_vec())),
        (CatalogKey::FieldNameOffsets, field_offsets()),
        (
            CatalogKey::Services,
            Value::List(vec![model::encoded_service(count, input_members)?]),
        ),
    ]
    .into_iter()
    .map(|(field, value)| Ok((Key::Field(field.field()?), value)))
    .collect::<TestResult<BTreeMap<_, _>>>()?;
    Ok(Value::Map(fields))
}

fn field_offsets() -> Value {
    Value::Bytes(
        (0_u32..6)
            .zip(1_u32..=6)
            .flat_map(|(start, end)| [start, end])
            .flat_map(u32::to_be_bytes)
            .collect(),
    )
}

fn extension(
    count: u32,
    first_table: Option<&str>,
    plan: impl Fn(u32) -> TestResult<Value>,
) -> TestResult<Value> {
    wire([
        (1, Value::Int(RUNTIME_METADATA_VERSION)),
        (2, values(count, plan)?),
        (3, values(count, |index| schema(index, first_table))?),
        (4, Value::List(Vec::new())),
        (5, values(count, coverage)?),
        (6, values(count, model::decision)?),
    ])
}

fn values(count: u32, make: impl Fn(u32) -> TestResult<Value>) -> TestResult<Value> {
    (0..count)
        .map(make)
        .collect::<TestResult<Vec<_>>>()
        .map(Value::List)
}

fn schema(index: u32, first_table: Option<&str>) -> TestResult<Value> {
    let table = match (index, first_table) {
        (0, Some(table)) => table.to_owned(),
        _ => format!("kind_{index}"),
    };
    let columns = (0_i64..6)
        .map(|scalar| {
            let field = scalar.checked_add(1).ok_or("fixture field overflow")?;
            wire([
                (1, Value::List(vec![Value::Int(field)])),
                (2, Value::Int(scalar)),
            ])
        })
        .collect::<TestResult<Vec<_>>>()?;
    wire([
        (1, Value::Text(format!("AWS::Example::Kind{index}"))),
        (2, Value::Text(table)),
        (3, Value::List(columns)),
        (4, Value::Null),
    ])
}

fn coverage(index: u32) -> TestResult<Value> {
    wire([
        (1, Value::Null),
        (2, Value::Text(format!("AWS::Example::Kind{index}"))),
        (3, Value::Bool(true)),
        (4, Value::Null),
        (5, Value::Bool(true)),
    ])
}

fn provenance(models: &[u8], source: &[u8], reviewed: &[u8]) -> TestResult<Value> {
    wire([
        (1, Value::Int(1)),
        (
            2,
            wire([(1, Value::Int(1)), (2, Value::Bytes(models.to_vec()))])?,
        ),
        (3, Value::Int(1)),
        (4, Value::Bytes(source.to_vec())),
        (5, Value::Null),
        (6, Value::Bytes(source.to_vec())),
        (7, Value::Bytes(reviewed.to_vec())),
    ])
}

fn key(id: u32) -> TestResult<Key> {
    Ok(Key::Field(FieldId::new(id)?))
}

fn map_mut(value: &mut Value) -> TestResult<&mut BTreeMap<Key, Value>> {
    match value {
        Value::Map(fields) => Ok(fields),
        _ => Err("fixture map missing".into()),
    }
}

fn wire(fields: impl IntoIterator<Item = (u32, Value)>) -> TestResult<Value> {
    fields
        .into_iter()
        .map(|(id, value)| Ok((key(id)?, value)))
        .collect::<TestResult<BTreeMap<_, _>>>()
        .map(Value::Map)
}
