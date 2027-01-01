use super::{CompileError, Registry, operation, service, shapes};
use crate::smithy::model::{ModelFile, Shape, ShapeKind, Target};
use inventory_core::{
    catalog::{CatalogKey, SHAPE_KINDS},
    record::{Key, ListRef, Record, Value, encode_list},
};
use std::collections::BTreeMap;

pub(super) fn map(
    entries: impl IntoIterator<Item = (CatalogKey, Value)>,
) -> Result<Value, CompileError> {
    entries
        .into_iter()
        .map(|(key, value)| Ok((Key::Field(key.field()?), value)))
        .collect::<Result<_, CompileError>>()
        .map(Value::Map)
}

pub(super) fn service(
    model: &ModelFile,
    registry: &Registry,
    service_name: &str,
) -> Result<Record, CompileError> {
    let indexes = indexes(model);
    let shapes = encode_shapes(model, registry, &indexes)?;
    let shape_offsets = shape_offsets(&shapes)?;
    let operations = encode_operations(model, &indexes)?;
    let mut fields = service::fields(model, service_name, &indexes)?;
    fields.extend([
        (CatalogKey::Operations, Value::List(operations)),
        (CatalogKey::Shapes, Value::List(shapes)),
        (CatalogKey::ShapeOffsets, Value::Bytes(shape_offsets)),
    ]);
    Ok(Record::encode(&map(fields)?)?)
}
fn shape_offsets(shapes: &[Value]) -> Result<Vec<u8>, CompileError> {
    let encoded = encode_list(shapes)?;
    let offsets = ListRef::from_bytes(&encoded)?.encoded_item_offsets()?;
    Ok(offsets
        .iter()
        .flat_map(|offset| offset.to_be_bytes())
        .collect())
}

fn indexes(model: &ModelFile) -> BTreeMap<&str, usize> {
    model
        .shapes
        .keys()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect()
}

fn encode_shapes(
    model: &ModelFile,
    registry: &Registry,
    indexes: &BTreeMap<&str, usize>,
) -> Result<Vec<Value>, CompileError> {
    model
        .shapes
        .iter()
        .map(|(id, shape)| {
            encode_shape(id, shape, registry, indexes, model).map_err(|error| error.in_shape(id))
        })
        .collect()
}

fn encode_operations(
    model: &ModelFile,
    indexes: &BTreeMap<&str, usize>,
) -> Result<Vec<Value>, CompileError> {
    model
        .shapes
        .iter()
        .filter(|(_, shape)| matches!(&shape.kind, ShapeKind::Operation { .. }))
        .map(|(id, shape)| {
            operation::encode(id, shape, model, indexes).map_err(|error| error.in_shape(id))
        })
        .collect()
}
fn encode_shape(
    id: &str,
    shape: &Shape,
    registry: &Registry,
    indexes: &BTreeMap<&str, usize>,
    model: &ModelFile,
) -> Result<Value, CompileError> {
    crate::smithy::model::validate_shape_traits(shape).map_err(CompileError::Trait)?;
    shapes::encode(id, shape, registry, indexes, &model.shapes)
}

pub(super) fn service_shape(model: &ModelFile) -> Result<(&str, &Shape), CompileError> {
    service::service_shape(model)
}

pub(super) fn name(id: &str) -> Value {
    Value::Text(short_name(id).to_owned())
}

pub(super) fn short_name(id: &str) -> &str {
    id.rsplit_once('#').map_or(id, |(_, name)| name)
}

pub(super) fn optional_target(
    target: &Option<Target>,
    indexes: &BTreeMap<&str, usize>,
) -> Result<Value, CompileError> {
    reference(
        target
            .as_ref()
            .map_or("smithy.api#Unit", |item_target| item_target.target.as_str()),
        indexes,
    )
}

pub(super) fn reference(id: &str, indexes: &BTreeMap<&str, usize>) -> Result<Value, CompileError> {
    if let Some(name) = prelude_shape(id) {
        return prelude_reference(name, id);
    }
    if let Some(index) = indexes.get(id) {
        return i64::try_from(*index)
            .map(Value::Int)
            .map_err(|_| CompileError::Target(id.into()));
    }
    Err(CompileError::Target(id.into()))
}

fn prelude_shape(id: &str) -> Option<&'static str> {
    match id {
        "smithy.api#Document" => Some("document"),
        "smithy.api#Unit" => Some("unit"),
        _ => prelude_scalar(id),
    }
}

pub(super) fn prelude_scalar(target: &str) -> Option<&'static str> {
    match target.strip_prefix("smithy.api#")? {
        "Blob" => Some("blob"),
        "Boolean" | "PrimitiveBoolean" => Some("boolean"),
        "String" => Some("string"),
        "Byte" | "PrimitiveByte" => Some("byte"),
        "Short" | "PrimitiveShort" => Some("short"),
        "Integer" | "PrimitiveInteger" => Some("integer"),
        "Long" | "PrimitiveLong" => Some("long"),
        "Float" | "PrimitiveFloat" => Some("float"),
        "Double" | "PrimitiveDouble" => Some("double"),
        "Timestamp" => Some("timestamp"),
        "BigInteger" => Some("bigInteger"),
        "BigDecimal" => Some("bigDecimal"),
        _ => None,
    }
}

fn prelude_reference(name: &str, id: &str) -> Result<Value, CompileError> {
    let code = SHAPE_KINDS
        .iter()
        .position(|kind| kind.eq_ignore_ascii_case(name))
        .filter(|code| *code <= 13)
        .ok_or_else(|| CompileError::Target(id.into()))?;
    let raw = i64::try_from(code)
        .ok()
        .and_then(|item_code| item_code.checked_add(1))
        .and_then(i64::checked_neg)
        .ok_or_else(|| CompileError::Target(id.into()))?;
    Ok(Value::Int(raw))
}
