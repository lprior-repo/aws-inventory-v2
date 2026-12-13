use super::*;

pub(super) fn collection_type(
    name: &str,
    kind: &str,
    member: Option<&ShapeRef>,
    key: Option<&ShapeRef>,
    value: Option<&ShapeRef>,
) -> Option<Result<String, CodegenError>> {
    match kind {
        "list" => Some(
            member
                .map(|shape| format!("Vec<{}>", shape.sdk_type))
                .ok_or_else(|| invalid(name, "list is missing member shape")),
        ),
        "map" => Some(match (key, value) {
            (Some(key), Some(value)) => Ok(format!(
                "std::collections::HashMap<{}, {}>",
                key.sdk_type, value.sdk_type
            )),
            _ => Err(invalid(name, "map is missing key or value shape")),
        }),
        _ => None,
    }
}

pub(super) fn build_field(
    service: Service<'_>,
    member: inventory_core::catalog::Member<'_>,
    owner: &str,
    model_shape: &JsonValue,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<FieldModel, CodegenError> {
    let name = member.name()?.to_owned();
    let service_name = service.name()?.to_owned();
    let model_member = object(model_shape, "members", owner)?
        .get(&name)
        .ok_or_else(|| invalid(&service_name, &format!("missing member {owner}.{name}")))?;
    let target = text(model_member, "target", owner)?;
    let reference = shape_reference(target, namespace, all_shapes, sdk_crate)?;
    let traits = model_member.get("traits").and_then(JsonValue::as_object);
    let json_name = traits
        .and_then(|traits| traits.get("smithy.api#jsonName"))
        .and_then(JsonValue::as_str)
        .map(str::to_owned);
    let xml_name = traits
        .and_then(|traits| traits.get("smithy.api#xmlName"))
        .and_then(JsonValue::as_str)
        .map(str::to_owned);
    let http_payload = traits.is_some_and(|traits| traits.contains_key("smithy.api#httpPayload"));
    Ok(FieldModel {
        id: member.id.value(),
        name: name.clone(),
        json_name,
        xml_name,
        http_payload,
        sdk_name: None,
        sdk_field_name: String::new(),
        sdk_field_optional: false,
        sdk_storage_type: String::new(),
        sdk_variant_name: None,
        sdk_variant_payload_type: None,
        shape: reference,
        deprecated: false,
        setter_deprecated: false,
        required: member.required,
    })
}

pub(super) fn shape_reference(
    target: &str,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<ShapeRef, CodegenError> {
    let name = target
        .rsplit('#')
        .next()
        .ok_or_else(|| invalid(target, "shape target has no name"))?;
    if let Some(prelude) = target.strip_prefix("smithy.api#") {
        return prelude_shape_ref(prelude, sdk_crate);
    }
    let model = model_shape_for_target(target, namespace, all_shapes)?;
    let modeled_kind = text(model, "type", target)?;
    let kind = if modeled_kind == "string" && !enum_values(model).is_empty() {
        "enum"
    } else {
        modeled_kind
    };
    Ok(ShapeRef {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type: shape_type(name, kind, model, namespace, all_shapes, sdk_crate)?,
        streaming: is_streaming(model),
    })
}

/// Smithy prelude scalars that members target are not catalog shapes. Each one gets a registry entry
/// so renderers resolve it like a modeled shape.
pub(super) fn with_prelude_shapes(
    mut shapes: Vec<ShapeModel>,
    sdk_crate: &str,
) -> Result<Vec<ShapeModel>, CodegenError> {
    let known = shapes
        .iter()
        .map(|shape| shape.name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let referenced = shapes
        .iter()
        .flat_map(|shape| {
            shape
                .members
                .iter()
                .map(|field| &field.shape)
                .chain(shape.member.iter())
                .chain(shape.key.iter())
                .chain(shape.value.iter())
        })
        .filter(|reference| prelude_kind(&reference.name).is_some())
        .map(|reference| reference.name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    for name in referenced.difference(&known) {
        shapes.push(prelude_shape_model(name, sdk_crate)?);
    }
    Ok(shapes)
}

pub(super) fn prelude_shape_model(name: &str, sdk_crate: &str) -> Result<ShapeModel, CodegenError> {
    let (kind, sdk_type) = prelude_type(name, sdk_crate)?;
    Ok(ShapeModel {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type,
        members: Vec::new(),
        member: None,
        key: None,
        value: None,
        streaming: false,
        enum_values: Vec::new(),
        build_fallible: false,
        deprecated: false,
    })
}

pub(super) fn prelude_shape_ref(name: &str, sdk_crate: &str) -> Result<ShapeRef, CodegenError> {
    let (kind, sdk_type) = prelude_type(name, sdk_crate)?;
    Ok(ShapeRef {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type,
        streaming: false,
    })
}

pub(super) fn prelude_kind(name: &str) -> Option<&'static str> {
    Some(match name {
        "String" | "string" => "string",
        "Blob" | "blob" => "blob",
        "Boolean" | "boolean" | "PrimitiveBoolean" => "boolean",
        "Byte" | "byte" | "PrimitiveByte" => "byte",
        "Short" | "short" | "PrimitiveShort" => "short",
        "Integer" | "integer" | "PrimitiveInteger" => "integer",
        "Long" | "long" | "PrimitiveLong" => "long",
        "Float" | "float" | "PrimitiveFloat" => "float",
        "Double" | "double" | "PrimitiveDouble" => "double",
        "Timestamp" | "timestamp" => "timestamp",
        "Document" | "document" => "document",
        "Unit" | "unit" => "unit",
        _ => return None,
    })
}

pub(super) fn prelude_type(
    name: &str,
    sdk_crate: &str,
) -> Result<(&'static str, String), CodegenError> {
    let kind = prelude_kind(name).ok_or_else(|| CodegenError::UnsupportedShape {
        name: name.to_owned(),
        kind: "smithy prelude".to_owned(),
    })?;
    let sdk_type = match kind {
        "string" => "String".to_owned(),
        "blob" => format!("{sdk_crate}::primitives::Blob"),
        "boolean" => "bool".to_owned(),
        "byte" => "i8".to_owned(),
        "short" => "i16".to_owned(),
        "integer" => "i32".to_owned(),
        "long" => "i64".to_owned(),
        "float" => "f32".to_owned(),
        "double" => "f64".to_owned(),
        "timestamp" => format!("{sdk_crate}::primitives::DateTime"),
        "document" => "aws_smithy_types::Document".to_owned(),
        _ => "()".to_owned(),
    };
    Ok((kind, sdk_type))
}

pub(super) fn collection_ref(
    target: Option<Target>,
    service: Service<'_>,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<Option<ShapeRef>, CodegenError> {
    let Some(target) = target else {
        return Ok(None);
    };
    match target {
        Target::Prelude(name) => Ok(Some(prelude_shape_ref(name, sdk_crate)?)),
        Target::Shape(index) => {
            let service_name = service.name()?.to_owned();
            let shape = service
                .shape(index)?
                .ok_or_else(|| invalid(&service_name, "catalog shape target is out of range"))?;
            let name = shape.name()?.to_owned();
            let shape_id = format!("{namespace}#{name}");
            let model_shape = all_shapes.get(&shape_id).ok_or_else(|| {
                invalid(&service_name, &format!("missing Smithy shape {shape_id}"))
            })?;
            let kind = scalar_kind(shape.kind()?);
            let sdk_type = shape_type(&name, &kind, model_shape, namespace, all_shapes, sdk_crate)?;
            Ok(Some(ShapeRef {
                name,
                kind,
                sdk_type,
                streaming: is_streaming(model_shape),
            }))
        }
        _ => Err(CodegenError::UnsupportedShape {
            name: format!("{target:?}"),
            kind: "catalog target kind".to_owned(),
        }),
    }
}

pub(super) fn is_streaming(model: &JsonValue) -> bool {
    model
        .get("traits")
        .and_then(|traits| traits.get("smithy.api#streaming"))
        .is_some()
}
pub(super) fn is_sparse(model: &JsonValue) -> bool {
    model
        .get("traits")
        .and_then(|traits| traits.get("smithy.api#sparse"))
        .is_some()
}

pub(super) fn shape_type(
    name: &str,
    kind: &str,
    model: &JsonValue,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<String, CodegenError> {
    shape_type_inner(
        name,
        kind,
        model,
        namespace,
        all_shapes,
        sdk_crate,
        &mut std::collections::BTreeSet::new(),
    )
}

pub(super) fn shape_type_inner(
    name: &str,
    kind: &str,
    model: &JsonValue,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
    collections: &mut std::collections::BTreeSet<String>,
) -> Result<String, CodegenError> {
    let kind = scalar_kind(kind);
    let kind = kind.as_str();
    if matches!(kind, "structure" | "union") || !enum_values(model).is_empty() {
        return Ok(format!("{sdk_crate}::types::{}", pascal_case(name)));
    }
    if kind == "blob" && is_streaming(model) {
        return Ok("aws_smithy_types::byte_stream::ByteStream".to_owned());
    }
    if matches!(kind, "list" | "map") {
        let id = format!("{namespace}#{name}");
        if !collections.insert(id.clone()) {
            return Err(invalid(name, "direct recursive collection type"));
        }
        let sparse = is_sparse(model);
        let rendered = match kind {
            "list" => target_sdk_type(
                model,
                "member",
                namespace,
                all_shapes,
                sdk_crate,
                collections,
            )
            .map(|member| {
                if sparse {
                    format!("Vec<Option<{member}>>")
                } else {
                    format!("Vec<{member}>")
                }
            }),
            "map" => {
                let key =
                    target_sdk_type(model, "key", namespace, all_shapes, sdk_crate, collections)?;
                let value = target_sdk_type(
                    model,
                    "value",
                    namespace,
                    all_shapes,
                    sdk_crate,
                    collections,
                )?;
                let value = if sparse {
                    format!("Option<{value}>")
                } else {
                    value
                };
                Ok(format!("std::collections::HashMap<{key}, {value}>"))
            }
            _ => Err(CodegenError::UnsupportedShape {
                name: name.to_owned(),
                kind: kind.to_owned(),
            }),
        };
        collections.remove(&id);
        return rendered;
    }
    match kind {
        "string" => Ok("String".to_owned()),
        "blob" => Ok(format!("{sdk_crate}::primitives::Blob")),
        "boolean" => Ok("bool".to_owned()),
        "byte" => Ok("i8".to_owned()),
        "short" => Ok("i16".to_owned()),
        "integer" => Ok("i32".to_owned()),
        "long" => Ok("i64".to_owned()),
        "float" => Ok("f32".to_owned()),
        "double" => Ok("f64".to_owned()),
        "timestamp" => Ok(format!("{sdk_crate}::primitives::DateTime")),
        "document" => Ok("aws_smithy_types::Document".to_owned()),
        "unit" => Ok("()".to_owned()),
        _ => Err(CodegenError::UnsupportedShape {
            name: name.to_owned(),
            kind: kind.to_owned(),
        }),
    }
}

pub(super) fn target_sdk_type(
    model: &JsonValue,
    key: &str,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
    collections: &mut std::collections::BTreeSet<String>,
) -> Result<String, CodegenError> {
    let target = object(model, key, "collection")?
        .get("target")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| invalid("collection", "missing string target"))?;
    if let Some(prelude) = target.strip_prefix("smithy.api#") {
        return prelude_type(prelude, sdk_crate).map(|(_, sdk_type)| sdk_type);
    }
    let model_target = model_shape_for_target(target, namespace, all_shapes)?;
    let kind = text(model_target, "type", target)?;
    let name = target
        .rsplit('#')
        .next()
        .ok_or_else(|| invalid(target, "collection target has no shape name"))?;
    shape_type_inner(
        name,
        kind,
        model_target,
        namespace,
        all_shapes,
        sdk_crate,
        collections,
    )
}

pub(super) fn model_shape_for_target<'a>(
    target: &str,
    namespace: &str,
    all_shapes: &'a serde_json::Map<String, JsonValue>,
) -> Result<&'a JsonValue, CodegenError> {
    let id = if target.contains('#') {
        target.to_owned()
    } else {
        format!("{namespace}#{target}")
    };
    all_shapes
        .get(&id)
        .ok_or_else(|| invalid(namespace, &format!("missing Smithy target shape {id}")))
}
/// Smithy `intEnum` is rendered as its backing `i32` by the SDK (no Rust enum), so it is an
/// `integer` scalar for type resolution.
pub(super) fn scalar_kind(kind: &str) -> String {
    match kind {
        "intEnum" => "integer".to_owned(),
        other => other.to_owned(),
    }
}

/// SDK variant identities, one per Smithy enum value. An `enum` shape is keyed by member name. An
/// enum trait entry (`{"value": "LOW", "name": "LowLatency"}`) is keyed by its `name`, the wire
/// `value` only when no `name` is given.
pub(super) fn enum_values(shape: &JsonValue) -> Vec<String> {
    if shape.get("type").and_then(JsonValue::as_str) == Some("enum") {
        return shape
            .get("members")
            .and_then(JsonValue::as_object)
            .into_iter()
            .flat_map(|members| members.keys().cloned())
            .collect();
    }
    shape
        .get("traits")
        .and_then(|traits| traits.get("smithy.api#enum"))
        .and_then(JsonValue::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            entry
                .get("name")
                .or_else(|| entry.get("value"))
                .and_then(JsonValue::as_str)
                .map(str::to_owned)
        })
        .collect()
}

pub(super) fn object<'a>(
    value: &'a JsonValue,
    field: &str,
    owner: &str,
) -> Result<&'a serde_json::Map<String, JsonValue>, CodegenError> {
    value
        .get(field)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| invalid(owner, &format!("missing object {field}")))
}

pub(super) fn text<'a>(
    value: &'a JsonValue,
    field: &str,
    owner: &str,
) -> Result<&'a str, CodegenError> {
    value
        .get(field)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| invalid(owner, &format!("missing string {field}")))
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, CodegenError> {
    fs::read(path).map_err(|source| io_error(path, source))
}

pub(crate) fn read_json(path: &Path) -> Result<JsonValue, CodegenError> {
    let bytes = fs::read(path).map_err(|source| io_error(path, source))?;
    serde_json::from_slice(&bytes).map_err(Into::into)
}

pub(crate) fn io_error(path: &Path, source: std::io::Error) -> CodegenError {
    CodegenError::Io {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn invalid(service: &str, detail: &str) -> CodegenError {
    CodegenError::InvalidModel {
        service: service.to_owned(),
        detail: detail.to_owned(),
    }
}
