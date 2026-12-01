use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::model::{CodegenError, FieldModel, InputShape, ShapeModel};

const INLINE_INPUT_SUPPORT_LINE_LIMIT: usize = 800;
const INPUT_HELPER_FILE_LINE_LIMIT: usize = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputEmission {
    pub support_source: String,
    pub setter_source: String,
    pub support_files: Vec<InputSupportFile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputSupportFile {
    pub relative_path: PathBuf,
    pub contents: String,
}

/// Emits typed setter code and, for large inputs, operation-local converter modules.
pub fn emit_input_setters(
    input: &InputShape,
    shapes: &[ShapeModel],
) -> Result<InputEmission, CodegenError> {
    let reachable = reachable_shapes(input, shapes)?;
    let converters = reachable
        .iter()
        .map(|shape| Ok((shape.name.clone(), emit_converter(shape)?)))
        .collect::<Result<Vec<_>, CodegenError>>()?;
    let has_document = reachable.iter().any(|shape| shape.kind == "document");
    let setters = input
        .fields
        .iter()
        .map(|field| emit_field_setter(field, "fields"))
        .collect::<Result<Vec<_>, _>>()?
        .join("\n");
    let (support_source, support_files) = emit_support(&input.method, has_document, converters)?;
    let allowed_ids = field_ids(&input.fields);
    let setter_source = format!(
        "let fields = match &input {{ inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error(\"operation input must be a record map\")), }};\nlet allowed_field_ids: &[u32] = &[{allowed_ids}];\nif fields.keys().any(|key| match key {{ inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }}) {{ return Err(input_value_error(\"operation input contains an unknown field\")); }}\n{setters}"
    );
    Ok(InputEmission {
        support_source,
        setter_source,
        support_files,
    })
}

fn emit_support(
    method: &str,
    has_document: bool,
    converters: Vec<(String, String)>,
) -> Result<(String, Vec<InputSupportFile>), CodegenError> {
    let inline_converters = converters
        .iter()
        .map(|(_, source)| source.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let document = if has_document {
        emit_document_converter()
    } else {
        String::new()
    };
    let support = format!(
        "fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError {{ inventory_sdk_runtime::SdkServiceError::invalid_input(message) }}\n{document}\n{inline_converters}"
    );
    if support.lines().count() <= INLINE_INPUT_SUPPORT_LINE_LIMIT {
        return Ok((support, Vec::new()));
    }
    let (module_source, chunks) = split_support(converters, document)?;
    let operation_source = format!(
        "#[path = \"op_{method}/input_converters/mod.rs\"] mod input_converters;\nuse input_converters::*;"
    );
    let module_file = InputSupportFile {
        relative_path: PathBuf::from("input_converters/mod.rs"),
        contents: module_source,
    };
    let support_files = std::iter::once(module_file)
        .chain(chunks.into_iter().map(|(name, contents)| InputSupportFile {
            relative_path: PathBuf::from(format!("input_converters/{name}")),
            contents,
        }))
        .collect();
    Ok((operation_source, support_files))
}

fn split_support(
    converters: Vec<(String, String)>,
    document: String,
) -> Result<(String, Vec<(String, String)>), CodegenError> {
    let chunks = partition_converters(converters)?;
    let declarations = (0..chunks.len())
        .map(|index| format!("mod part_{index:03};\npub(crate) use part_{index:03}::*;\n"))
        .collect::<String>();
    let chunks = chunks
        .into_iter()
        .enumerate()
        .map(|(index, converters)| {
            let source = converters.join("\n");
            (
                format!("part_{index:03}.rs"),
                format!("use super::*;\n{source}"),
            )
        })
        .collect();
    let document = parent_visible_function(document);
    let module_source = format!(
        "pub(super) fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError {{ inventory_sdk_runtime::SdkServiceError::invalid_input(message) }}\n{document}\n{declarations}"
    );
    Ok((module_source, chunks))
}

fn partition_converters(
    converters: Vec<(String, String)>,
) -> Result<Vec<Vec<String>>, CodegenError> {
    let (mut chunks, current, _) = converters.into_iter().try_fold(
        (Vec::new(), Vec::new(), 0usize),
        |(mut chunks, mut current, lines), (name, source)| {
            let source_lines = source.lines().count();
            if source_lines >= INPUT_HELPER_FILE_LINE_LIMIT {
                return Err(unsupported(
                    &name,
                    "input converter exceeds generated file limit",
                ));
            }
            let added_lines = source_lines.saturating_add(usize::from(!current.is_empty()));
            let lines = if lines.saturating_add(added_lines) > INPUT_HELPER_FILE_LINE_LIMIT - 1 {
                chunks.push(std::mem::take(&mut current));
                0
            } else {
                lines
            };
            let separator = usize::from(!current.is_empty());
            current.push(format!("pub(crate) {source}"));
            Ok((
                chunks,
                current,
                lines.saturating_add(separator).saturating_add(source_lines),
            ))
        },
    )?;
    if !current.is_empty() {
        chunks.push(current);
    }
    Ok(chunks)
}

fn parent_visible_function(source: String) -> String {
    source.replacen("fn ", "pub(super) fn ", 1)
}

/// Iterative graph walk: each Smithy node enters `pending` once after its first
/// visit; each node has a finite member/ref list, so the walk terminates after
/// at most the reachable node/edge count, including self-recursive shapes.
fn reachable_shapes<'a>(
    input: &InputShape,
    shapes: &'a [ShapeModel],
) -> Result<Vec<&'a ShapeModel>, CodegenError> {
    let pending = input
        .fields
        .iter()
        .map(|field| field.shape.name.clone())
        .collect::<BTreeSet<_>>();
    let bound = input.fields.len().saturating_add(shapes.len());
    let (_, _, reachable, failure) = (0..bound).fold(
        (pending, BTreeSet::new(), Vec::new(), None),
        |(mut pending, mut visited, mut reachable, mut failure), _| {
            if failure.is_some() {
                return (pending, visited, reachable, failure);
            }
            if let Some(name) = pending.pop_first() {
                if visited.insert(name.clone()) {
                    match shapes.iter().find(|shape| shape.name == name) {
                        Some(shape) => {
                            shape
                                .members
                                .iter()
                                .map(|member| member.shape.name.clone())
                                .chain(
                                    shape
                                        .member
                                        .iter()
                                        .chain(shape.key.iter())
                                        .chain(shape.value.iter())
                                        .map(|member| member.name.clone()),
                                )
                                .filter(|child| !visited.contains(child))
                                .for_each(|child| {
                                    pending.insert(child);
                                });
                            reachable.push(shape);
                        }
                        None => failure = Some(unsupported(&name, "missing shape definition")),
                    }
                }
            }
            (pending, visited, reachable, failure)
        },
    );
    match failure {
        Some(error) => Err(error),
        None => Ok(reachable),
    }
}

fn field_ids(fields: &[FieldModel]) -> String {
    fields
        .iter()
        .map(|field| field.id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn emit_field_setter(field: &FieldModel, map: &str) -> Result<String, CodegenError> {
    let lookup = format!(
        "{map}.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new({}).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?))",
        field.id
    );
    let Some(sdk_name) = field.sdk_name.as_deref() else {
        if field.required {
            return Err(unsupported(
                &field.name,
                "missing verified SDK builder setter",
            ));
        }
        return Ok(format!(
            "if {lookup}.is_some() {{ return Err(input_value_error({:?})); }}",
            format!("unsupported input field {}", field.name)
        ));
    };
    let converted = format!(
        "convert_{}(field_value)?",
        converter_name(&field.shape.name)
    );
    let payload = if is_boxed(&field.sdk_storage_type) {
        format!("Box::new({converted})")
    } else {
        converted
    };
    Ok(format!(
        "let builder = match {lookup} {{ Some(field_value) => builder.set_{sdk_name}(Some({payload})), None if {} => return Err(input_value_error({:?})), None => builder, }};",
        field.required,
        format!("missing required field {}", field.name)
    ))
}

fn emit_converter(shape: &ShapeModel) -> Result<String, CodegenError> {
    let body = match shape.kind.as_str() {
        "string" => match_body(shape, "Text", "String::from(value.as_str())"),
        "enum" => match_body(
            shape,
            "Text",
            &format!("{}::from(value.as_str())", shape.sdk_type),
        ),
        "boolean" => match_body(shape, "Bool", "*value"),
        "byte" | "short" | "integer" | "long" => format!(
            "match value {{ inventory_core::record::Value::Int(value) => <{}>::try_from(*value).map_err(|_| input_value_error({:?})), _ => Err(input_value_error({:?})) }}",
            shape.sdk_type, shape.name, shape.name
        ),
        "float" | "double" => float_body(shape)?,
        "blob" => blob_body(shape)?,
        "timestamp" => match_body(
            shape,
            "Time",
            &format!(
                "{}::from_secs_and_nanos(value.seconds(), value.nanoseconds())",
                shape.sdk_type
            ),
        ),
        "unit" => match_body(shape, "Null", "()"),
        "list" => list_body(shape)?,
        "map" => map_body(shape)?,
        "structure" => structure_body(shape)?,
        "union" => union_body(shape)?,
        "document" => "convert_document_value(value)".to_owned(),
        kind => return Err(unsupported(&shape.name, kind)),
    };
    Ok(format!(
        "fn convert_{}(value: &inventory_core::record::Value) -> Result<{}, inventory_sdk_runtime::SdkServiceError> {{ {body} }}",
        converter_name(&shape.name),
        shape.sdk_type
    ))
}

fn match_body(shape: &ShapeModel, variant: &str, expression: &str) -> String {
    format!(
        "match value {{ inventory_core::record::Value::{variant}(value) => Ok({expression}), _ => Err(input_value_error({:?})) }}",
        shape.name
    )
}

fn blob_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let constructor = match (shape.streaming, shape.sdk_type.rsplit("::").next()) {
        (false, Some("Blob")) => format!("{}::new(value.clone())", shape.sdk_type),
        (true, Some("ByteStream")) => format!("{}::from(value.clone())", shape.sdk_type),
        (false, _) => return Err(unsupported(&shape.name, "non-streaming blob SDK type")),
        (true, _) => return Err(unsupported(&shape.name, "streaming blob SDK type")),
    };
    Ok(match_body(shape, "Bytes", &constructor))
}

fn float_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let conversion = match shape.sdk_type.as_str() {
        "f64" => format!(
            "{{ let number = value.to_f64(); if number.is_finite() {{ Ok(number) }} else {{ Err(input_value_error({name:?})) }} }}",
            name = shape.name
        ),
        "f32" => format!(
            "{{ let number = value.to_f64(); if number.is_finite() {{ let converted = number as f32; if converted.is_finite() {{ Ok(converted) }} else {{ Err(input_value_error({name:?})) }} }} else {{ Err(input_value_error({name:?})) }} }}",
            name = shape.name
        ),
        kind => return Err(unsupported(&shape.name, kind)),
    };
    Ok(format!(
        "match value {{ inventory_core::record::Value::Float(value) => {conversion}, _ => Err(input_value_error({:?})) }}",
        shape.name
    ))
}

fn list_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let member = shape
        .member
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "list member missing"))?;
    let element = element_expression(
        &format!("convert_{}", converter_name(&member.name)),
        sparse_list(&shape.sdk_type),
    );
    Ok(format!(
        "match value {{ inventory_core::record::Value::List(values) => values.iter().map(|value| {element}).collect::<Result<{}, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error({:?})) }}",
        shape.sdk_type, shape.name
    ))
}

fn map_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let key = shape
        .key
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "map key missing"))?;
    let value = shape
        .value
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "map value missing"))?;
    let value_expr = element_expression(
        &format!("convert_{}", converter_name(&value.name)),
        sparse_map_value(&shape.sdk_type),
    );
    Ok(format!(
        "match value {{ inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| {{ let key_value = match key {{ inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error({name:?})), }}; Ok((convert_{key_name}(&key_value)?, {value_expr}?)) }}).collect::<Result<{}, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error({name:?})) }}",
        shape.sdk_type,
        key_name = converter_name(&key.name),
        name = shape.name
    ))
}

fn structure_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let setters = shape
        .members
        .iter()
        .map(|field| emit_field_setter(field, "members"))
        .collect::<Result<Vec<_>, CodegenError>>()?
        .join("\n");
    let allowed_ids = field_ids(&shape.members);
    let finish = if shape.build_fallible {
        "builder.build().map_err(|error| input_value_error(error.to_string()))"
    } else {
        "Ok(builder.build())"
    };
    Ok(format!(
        "match value {{ inventory_core::record::Value::Map(members) => {{ let allowed_ids: &[u32] = &[{allowed_ids}]; if members.keys().any(|key| match key {{ inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }}) {{ return Err(input_value_error(\"structure contains an unknown member\")); }} let builder = {}::builder(); {setters} {finish} }}, _ => Err(input_value_error({:?})) }}",
        shape.sdk_type, shape.name
    ))
}

fn union_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let variants = shape
        .members
        .iter()
        .map(|field| {
            let variant_name = field
                .sdk_variant_name
                .as_deref()
                .ok_or_else(|| unsupported(&field.name, "missing verified SDK union variant"))?;
            match field.sdk_variant_payload_type.as_deref() {
                Some(payload_type) => {
                    let payload = compact(payload_type);
                    let (boxed, inner) = match boxed_inner(&payload) {
                        Some(inner) => (true, inner),
                        None => (false, payload.as_str()),
                    };
                    if type_base(inner) != type_base(&field.shape.sdk_type) {
                        return Err(unsupported(&field.name, "SDK union payload type mismatch"));
                    }
                    let converted = format!("convert_{}(value)?", converter_name(&field.shape.name));
                    let payload_value = if boxed { format!("Box::new({converted})") } else { converted };
                    Ok(format!(
                        "inventory_core::record::Key::Field(field_id) if field_id.value() == {} => Ok({}::{}({payload_value})),",
                        field.id, shape.sdk_type, variant_name
                    ))
                }
                None => Ok(format!(
                    "inventory_core::record::Key::Field(field_id) if field_id.value() == {} => match value {{ inventory_core::record::Value::Null => Ok({}::{}), _ => Err(input_value_error(\"unit union variant must be null\")), }},",
                    field.id,
                    shape.sdk_type,
                    variant_name
                )),
            }
        })
        .collect::<Result<Vec<_>, CodegenError>>()?
        .join("\n");
    Ok(format!(
        "match value {{ inventory_core::record::Value::Map(members) if members.len() == 1 => {{ let (key, value) = members.iter().next().ok_or_else(|| input_value_error({name:?}))?; match key {{ {variants} _ => Err(input_value_error({name:?})) }} }}, _ => Err(input_value_error({name:?})) }}",
        name = shape.name
    ))
}

fn emit_document_converter() -> String {
    "fn convert_document_value(value: &inventory_core::record::Value) -> Result<aws_smithy_types::Document, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Null => Ok(aws_smithy_types::Document::Null), inventory_core::record::Value::Bool(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Int(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Float(value) => Ok(aws_smithy_types::Document::from(value.to_f64())), inventory_core::record::Value::Text(value) => Ok(aws_smithy_types::Document::from(value.clone())), inventory_core::record::Value::List(values) => values.iter().map(convert_document_value).collect::<Result<Vec<_>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| match key { inventory_core::record::Key::Name(name) => Ok((name.clone(), convert_document_value(value)?)), inventory_core::record::Key::Field(_) => Err(input_value_error(\"document map keys must be names\")), }).collect::<Result<std::collections::HashMap<_, _>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Bytes(_) | inventory_core::record::Value::Time(_) => Err(input_value_error(\"document cannot contain bytes or time\")), } }".to_owned()
}

fn unsupported(name: &str, kind: &str) -> CodegenError {
    CodegenError::UnsupportedShape {
        name: name.to_owned(),
        kind: kind.to_owned(),
    }
}

/// The byte encoding and trailing length preserve uniqueness after normalizing the readable prefix.
fn converter_name(name: &str) -> String {
    let readable = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    let encoded = name.bytes().fold(
        String::with_capacity(name.len().saturating_mul(2)),
        |mut encoded, byte| {
            encoded.push_str(&format!("{byte:02x}"));
            encoded
        },
    );
    format!("{readable}_{encoded}_{}", name.len())
}

fn compact(ty: &str) -> String {
    ty.chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

/// Base identifier of a token path: `::a::b::Name<T>` -> `Name`.
fn type_base(ty: &str) -> &str {
    let base = ty.split_once('<').map_or(ty, |(base, _)| base);
    base.rsplit("::").next().unwrap_or_default()
}

fn generic_argument(ty: &str) -> Option<&str> {
    ty.split_once('<')
        .map(|(_, arguments)| arguments.strip_suffix('>').unwrap_or(arguments))
}

fn is_option(ty: &str) -> bool {
    type_base(ty) == "Option" && ty.contains('<')
}

fn boxed_inner(ty: &str) -> Option<&str> {
    (type_base(ty) == "Box")
        .then(|| generic_argument(ty))
        .flatten()
}

/// Whether a builder storage type is `Box<T>`, directly or inside `Option`.
fn is_boxed(storage: &str) -> bool {
    let ty = compact(storage);
    let inner = if is_option(&ty) {
        generic_argument(&ty)
    } else {
        Some(ty.as_str())
    };
    inner.and_then(boxed_inner).is_some()
}

/// The SDK models sparse lists as `Vec<Option<T>>`.
fn sparse_list(sdk_type: &str) -> bool {
    generic_argument(&compact(sdk_type)).is_some_and(is_option)
}

/// The SDK models sparse map values as `HashMap<K, Option<V>>`.
fn sparse_map_value(sdk_type: &str) -> bool {
    generic_argument(&compact(sdk_type))
        .and_then(|arguments| arguments.split_once(','))
        .is_some_and(|(_, value)| is_option(value))
}

fn element_expression(convert: &str, sparse: bool) -> String {
    if sparse {
        format!(
            "match value {{ inventory_core::record::Value::Null => Ok(None), _ => {convert}(value).map(Some) }}"
        )
    } else {
        format!("{convert}(value)")
    }
}

#[cfg(test)]
mod tests {
    use super::{converter_name, emit_input_setters};
    use crate::model::{CodegenError, FieldModel, InputShape, ShapeModel, ShapeRef};

    fn emitted_source(input: &InputShape, shapes: &[ShapeModel]) -> Result<String, CodegenError> {
        let emission = emit_input_setters(input, shapes)?;
        Ok(format!(
            "{}\n{}",
            emission.support_source, emission.setter_source
        ))
    }

    fn field(id: u32, name: &str, sdk_name: &str, shape: ShapeRef, required: bool) -> FieldModel {
        let sdk_storage_type = shape.sdk_type.clone();
        FieldModel {
            id,
            name: name.to_owned(),
            sdk_name: Some(sdk_name.to_owned()),
            sdk_field_name: name.to_owned(),
            sdk_field_optional: !required,
            sdk_storage_type,
            sdk_variant_name: None,
            sdk_variant_payload_type: None,
            shape,
            required,
        }
    }

    fn shape_ref(name: &str, kind: &str, sdk_type: &str) -> ShapeRef {
        ShapeRef {
            name: name.to_owned(),
            kind: kind.to_owned(),
            sdk_type: sdk_type.to_owned(),
            streaming: false,
        }
    }

    fn converter(name: &str) -> String {
        format!("convert_{}", converter_name(name))
    }

    fn sts_input() -> InputShape {
        InputShape {
            operation: "AssumeRole".to_owned(),
            method: "assume_role".to_owned(),
            sdk_type: "aws_sdk_sts::operation::assume_role::AssumeRoleInput".to_owned(),
            fields: vec![field(
                41,
                "Tags",
                "tags",
                shape_ref(
                    "com.amazonaws.sts#Tag",
                    "structure",
                    "aws_sdk_sts::types::Tag",
                ),
                false,
            )],
        }
    }

    fn sts_shapes() -> Vec<ShapeModel> {
        let string = || shape_ref("com.amazonaws.sts#String", "string", "String");
        vec![
            ShapeModel {
                name: "com.amazonaws.sts#Tag".to_owned(),
                kind: "structure".to_owned(),
                sdk_type: "aws_sdk_sts::types::Tag".to_owned(),
                streaming: false,
                members: vec![
                    field(42, "Key", "key", string(), true),
                    field(43, "Value", "value", string(), true),
                ],
                member: None,
                key: None,
                value: None,
                enum_values: Vec::new(),
                build_fallible: false,
            },
            ShapeModel {
                name: "com.amazonaws.sts#String".to_owned(),
                kind: "string".to_owned(),
                sdk_type: "String".to_owned(),
                streaming: false,
                members: Vec::new(),
                member: None,
                key: None,
                value: None,
                enum_values: Vec::new(),
                build_fallible: false,
            },
        ]
    }

    #[test]
    fn emits_resolved_sts_sdk_structure_and_field_names() {
        let source =
            emitted_source(&sts_input(), &sts_shapes()).expect("emits resolved STS input setters");
        assert!(source.contains("aws_sdk_sts::types::Tag::builder()"));
        assert!(source.contains("builder.set_tags"));
        let string_converter = converter("com.amazonaws.sts#String");
        assert!(source.contains(&format!(
            "builder.set_key(Some({string_converter}(field_value)?))"
        )));
        assert!(source.contains(&format!(
            "builder.set_value(Some({string_converter}(field_value)?))"
        )));
        assert!(source.contains(&format!("fn {string_converter}(")));
        assert!(source.contains("operation input contains an unknown field"));
        assert!(source.contains("Ok(builder.build())"));
    }

    #[test]
    fn emits_error_mapping_for_fallible_sdk_structure_builders() -> Result<(), CodegenError> {
        let mut shapes = sts_shapes();
        if let Some(shape) = shapes
            .iter_mut()
            .find(|shape| shape.name == "com.amazonaws.sts#Tag")
        {
            shape.build_fallible = true;
        }
        let source = emitted_source(&sts_input(), &shapes)?;
        assert!(
            source
                .contains("builder.build().map_err(|error| input_value_error(error.to_string()))")
        );
        Ok(())
    }

    #[test]
    fn emits_byte_stream_conversion_for_streaming_blobs() {
        let mut blob_ref = shape_ref(
            "com.amazonaws.s3#StreamingBlob",
            "blob",
            "aws_smithy_types::byte_stream::ByteStream",
        );
        blob_ref.streaming = true;
        let input = InputShape {
            operation: "PutObject".to_owned(),
            method: "put_object".to_owned(),
            sdk_type: "aws_sdk_s3::operation::put_object::PutObjectInput".to_owned(),
            fields: vec![field(13, "Body", "body", blob_ref.clone(), false)],
        };
        let blob = ShapeModel {
            name: blob_ref.name,
            kind: blob_ref.kind,
            sdk_type: blob_ref.sdk_type,
            streaming: true,
            members: Vec::new(),
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
        };
        let source = emitted_source(&input, &[blob]).expect("emits byte stream conversion");
        assert!(source.contains("ByteStream::from(value.clone())"));
    }

    fn example_union_shape() -> ShapeModel {
        let mut payload = field(
            82,
            "Payload",
            "",
            shape_ref("example#String", "string", "String"),
            false,
        );
        payload.sdk_name = None;
        payload.sdk_variant_name = Some("RenamedPayload".to_owned());
        payload.sdk_variant_payload_type = Some("String".to_owned());
        let mut unit = field(
            83,
            "Marker",
            "",
            shape_ref("example#Unit", "unit", "()"),
            false,
        );
        unit.sdk_name = None;
        unit.sdk_variant_name = Some("Marker".to_owned());
        ShapeModel {
            name: "example#Choice".to_owned(),
            kind: "union".to_owned(),
            sdk_type: "aws_sdk_ec2::types::ExampleUnion".to_owned(),
            streaming: false,
            members: vec![payload, unit],
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
        }
    }

    fn example_leaf_shape(name: &str, kind: &str, sdk_type: &str) -> ShapeModel {
        ShapeModel {
            name: name.to_owned(),
            kind: kind.to_owned(),
            sdk_type: sdk_type.to_owned(),
            streaming: false,
            members: Vec::new(),
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
        }
    }

    #[test]
    fn emits_source_verified_payload_and_unit_union_variants() {
        let input = InputShape {
            operation: "Example".to_owned(),
            method: "example".to_owned(),
            sdk_type: "aws_sdk_ec2::operation::example::ExampleInput".to_owned(),
            fields: vec![field(
                81,
                "Choice",
                "choice",
                shape_ref(
                    "example#Choice",
                    "union",
                    "aws_sdk_ec2::types::ExampleUnion",
                ),
                false,
            )],
        };
        let shapes = vec![
            example_union_shape(),
            example_leaf_shape("example#String", "string", "String"),
            example_leaf_shape("example#Unit", "unit", "()"),
        ];
        let source = emitted_source(&input, &shapes).expect("emits source-verified union variants");
        assert!(source.contains("ExampleUnion::RenamedPayload"));
        assert!(source.contains("ExampleUnion::Marker"));
        assert!(source.contains("unit union variant must be null"));
    }

    #[test]
    fn optional_fields_without_a_verified_setter_fail_closed_when_supplied() {
        let mut input = sts_input();
        if let Some(field) = input.fields.first_mut() {
            field.sdk_name = None;
        }
        let source = emitted_source(&input, &sts_shapes())
            .expect("optional field without a setter still emits a fail-closed check");
        assert!(source.contains("unsupported input field Tags"));
    }

    #[test]
    fn required_fields_without_a_verified_setter_fail_generation() {
        let mut input = sts_input();
        if let Some(field) = input.fields.first_mut() {
            field.sdk_name = None;
            field.required = true;
        }
        assert!(emit_input_setters(&input, &sts_shapes()).is_err());
    }

    #[test]
    fn sparse_lists_and_boxed_fields_use_real_sdk_types() {
        let tag = shape_ref(
            "com.amazonaws.sts#Tag",
            "structure",
            "aws_sdk_sts::types::Tag",
        );
        let tag_list = ShapeRef {
            name: "com.amazonaws.sts#TagList".to_owned(),
            kind: "list".to_owned(),
            sdk_type: "Vec<::std::option::Option<aws_sdk_sts::types::Tag>>".to_owned(),
            streaming: false,
        };
        let mut owner = field(44, "Owner", "owner", tag.clone(), false);
        owner.sdk_storage_type =
            "::std::option::Option<::std::boxed::Box<aws_sdk_sts::types::Tag>>".to_owned();
        let input = InputShape {
            operation: "AssumeRole".to_owned(),
            method: "assume_role".to_owned(),
            sdk_type: "aws_sdk_sts::operation::assume_role::AssumeRoleInput".to_owned(),
            fields: vec![field(45, "Tags", "tags", tag_list.clone(), false), owner],
        };
        let mut shapes = sts_shapes();
        shapes.push(ShapeModel {
            name: tag_list.name,
            kind: tag_list.kind,
            sdk_type: tag_list.sdk_type,
            streaming: false,
            members: Vec::new(),
            member: Some(tag),
            key: None,
            value: None,
            enum_values: Vec::new(),
            build_fallible: false,
        });
        let source = emitted_source(&input, &shapes).expect("sparse list and boxed field emit");
        assert!(source.contains("inventory_core::record::Value::Null => Ok(None)"));
        assert!(source.contains(&format!(
            "builder.set_owner(Some(Box::new({}(field_value)?)))",
            converter("com.amazonaws.sts#Tag")
        )));
    }

    fn dynamodb_put_item_fixture() -> (InputShape, Vec<ShapeModel>) {
        let string = shape_ref("com.amazonaws.dynamodb#String", "string", "String");
        let attribute = shape_ref(
            "com.amazonaws.dynamodb#AttributeValue",
            "union",
            "aws_sdk_dynamodb::types::AttributeValue",
        );
        let list = shape_ref(
            "com.amazonaws.dynamodb#AttributeValueList",
            "list",
            "Vec<aws_sdk_dynamodb::types::AttributeValue>",
        );
        let mut item = field(
            2,
            "Item",
            "item",
            shape_ref(
                "com.amazonaws.dynamodb#AttributeMap",
                "map",
                "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>",
            ),
            false,
        );
        item.sdk_storage_type =
            "Option<std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>>"
                .to_owned();
        let input = InputShape {
            operation: "PutItem".to_owned(),
            method: "put_item".to_owned(),
            sdk_type: "aws_sdk_dynamodb::operation::put_item::PutItemInput".to_owned(),
            fields: vec![
                field(1, "TableName", "table_name", string.clone(), true),
                item,
                field(
                    3,
                    "ReturnValues",
                    "return_values",
                    shape_ref(
                        "com.amazonaws.dynamodb#ReturnValue",
                        "enum",
                        "aws_sdk_dynamodb::types::ReturnValue",
                    ),
                    false,
                ),
            ],
        };
        let shapes = dynamodb_shapes(&string, &attribute, &list);
        (input, shapes)
    }

    fn dynamodb_shapes(
        string: &ShapeRef,
        attribute: &ShapeRef,
        list: &ShapeRef,
    ) -> Vec<ShapeModel> {
        vec![
            dynamodb_attribute_map_shape(string, attribute),
            dynamodb_attribute_union_shape(string, attribute, list),
            ShapeModel {
                name: list.name.clone(),
                kind: "list".to_owned(),
                sdk_type: list.sdk_type.clone(),
                members: Vec::new(),
                member: Some(attribute.clone()),
                key: None,
                value: None,
                streaming: false,
                enum_values: Vec::new(),
                build_fallible: false,
            },
            example_leaf_shape(&string.name, &string.kind, &string.sdk_type),
            ShapeModel {
                name: "com.amazonaws.dynamodb#ReturnValue".to_owned(),
                kind: "enum".to_owned(),
                sdk_type: "aws_sdk_dynamodb::types::ReturnValue".to_owned(),
                members: Vec::new(),
                member: None,
                key: None,
                value: None,
                streaming: false,
                enum_values: vec!["NONE".to_owned(), "ALL_OLD".to_owned()],
                build_fallible: false,
            },
        ]
    }

    fn dynamodb_attribute_map_shape(string: &ShapeRef, attribute: &ShapeRef) -> ShapeModel {
        ShapeModel {
            name: "com.amazonaws.dynamodb#AttributeMap".to_owned(),
            kind: "map".to_owned(),
            sdk_type: "std::collections::HashMap<String, aws_sdk_dynamodb::types::AttributeValue>"
                .to_owned(),
            members: Vec::new(),
            member: None,
            key: Some(string.clone()),
            value: Some(attribute.clone()),
            streaming: false,
            enum_values: Vec::new(),
            build_fallible: false,
        }
    }

    fn dynamodb_attribute_union_shape(
        string: &ShapeRef,
        attribute: &ShapeRef,
        list: &ShapeRef,
    ) -> ShapeModel {
        ShapeModel {
            name: attribute.name.clone(),
            kind: "union".to_owned(),
            sdk_type: attribute.sdk_type.clone(),
            members: vec![
                dynamodb_union_field(4, "S", string.clone(), "String"),
                dynamodb_union_field(
                    5,
                    "L",
                    list.clone(),
                    "Vec<aws_sdk_dynamodb::types::AttributeValue>",
                ),
            ],
            member: None,
            key: None,
            value: None,
            streaming: false,
            enum_values: Vec::new(),
            build_fallible: false,
        }
    }

    fn dynamodb_union_field(id: u32, variant: &str, shape: ShapeRef, payload: &str) -> FieldModel {
        let mut member = field(id, variant, "", shape, false);
        member.sdk_name = None;
        member.sdk_variant_name = Some(variant.to_owned());
        member.sdk_variant_payload_type = Some(payload.to_owned());
        member
    }

    #[test]
    fn emits_pinned_dynamodb_put_item_input_setters_and_nested_shapes() {
        let (input, shapes) = dynamodb_put_item_fixture();
        let source = emitted_source(&input, &shapes).expect("emits DynamoDB PutItem input setters");
        assert!(source.contains(&format!(
            "builder.set_table_name(Some({}(field_value)?))",
            converter("com.amazonaws.dynamodb#String")
        )));
        assert!(source.contains(&format!(
            "builder.set_item(Some({}(field_value)?))",
            converter("com.amazonaws.dynamodb#AttributeMap")
        )));
        assert!(source.contains(&format!(
            "builder.set_return_values(Some({}(field_value)?))",
            converter("com.amazonaws.dynamodb#ReturnValue")
        )));
        assert!(source.contains(&format!(
            "AttributeValue::S({}(value)?)",
            converter("com.amazonaws.dynamodb#String")
        )));
        assert!(source.contains(&format!(
            "AttributeValue::L({}(value)?)",
            converter("com.amazonaws.dynamodb#AttributeValueList")
        )));
        assert!(source.contains("ReturnValue::from(value.as_str())"));
    }

    #[test]
    fn case_colliding_shape_names_emit_distinct_converters() {
        let upper = shape_ref("String", "string", "String");
        let lower = shape_ref("string", "string", "String");
        let input = InputShape {
            operation: "CollisionProbe".to_owned(),
            method: "collision_probe".to_owned(),
            sdk_type: "example::CollisionProbeInput".to_owned(),
            fields: vec![
                field(51, "Upper", "upper", upper.clone(), false),
                field(52, "Lower", "lower", lower.clone(), false),
            ],
        };
        let shapes = vec![
            example_leaf_shape(&upper.name, &upper.kind, &upper.sdk_type),
            example_leaf_shape(&lower.name, &lower.kind, &lower.sdk_type),
        ];
        let source = emitted_source(&input, &shapes).expect("emits colliding shape names");
        let upper_converter = converter("String");
        let lower_converter = converter("string");
        assert_ne!(upper_converter, lower_converter);
        assert!(source.contains(&format!("fn {upper_converter}(")));
        assert!(source.contains(&format!("fn {lower_converter}(")));
        assert!(source.contains(&format!("{upper_converter}(field_value)?")));
        assert!(source.contains(&format!("{lower_converter}(field_value)?")));
    }

    fn large_input_fixture() -> (InputShape, Vec<ShapeModel>) {
        let shapes = (0u32..1199)
            .map(|index| {
                let name = format!("fixture#Node{index:04}");
                let next = index.saturating_add(1);
                let next_name = format!("fixture#Node{next:04}");
                let target = if index == 1198 {
                    shape_ref(&next_name, "string", "String")
                } else {
                    shape_ref(&next_name, "structure", "example::Node")
                };
                ShapeModel {
                    name,
                    kind: "structure".to_owned(),
                    sdk_type: "example::Node".to_owned(),
                    streaming: false,
                    build_fallible: false,
                    members: vec![field(2, "Next", "next", target, false)],
                    member: None,
                    key: None,
                    value: None,
                    enum_values: Vec::new(),
                }
            })
            .chain(std::iter::once(example_leaf_shape(
                "fixture#Node1199",
                "string",
                "String",
            )))
            .collect();
        let input = InputShape {
            operation: "LargeFixture".to_owned(),
            method: "large_fixture".to_owned(),
            sdk_type: "example::LargeFixtureInput".to_owned(),
            fields: vec![field(
                1,
                "Root",
                "root",
                shape_ref("fixture#Node0000", "structure", "example::Node"),
                false,
            )],
        };
        (input, shapes)
    }

    #[test]
    fn large_converter_graph_emits_bounded_deterministic_files() {
        let (input, shapes) = large_input_fixture();
        let emission = emit_input_setters(&input, &shapes)
            .expect("large input converters split into helper modules");
        assert!(emission.support_source.contains("input_converters/mod.rs"));
        assert!(emission.setter_source.lines().count() < 900);
        assert!(emission.support_files.len() > 1);
        let repeated = emit_input_setters(&input, &shapes)
            .expect("large input helper module ordering is deterministic");
        assert_eq!(emission, repeated);
        assert!(
            emission
                .support_files
                .iter()
                .all(|file| file.contents.lines().count() <= 950)
        );
        assert!(
            emission
                .support_files
                .iter()
                .all(|file| file.relative_path.starts_with("input_converters"))
        );
        assert_eq!(
            emission
                .support_files
                .iter()
                .map(|file| file.contents.matches("pub(crate) fn convert_").count())
                .sum::<usize>(),
            1200
        );
    }

    #[test]
    fn recursive_shapes_emit_one_converter_without_recursive_codegen() {
        let shape_ref = ShapeRef {
            name: "example#Recursive".to_owned(),
            kind: "structure".to_owned(),
            sdk_type: "aws_sdk_ec2::types::Recursive".to_owned(),
            streaming: false,
        };
        let input = InputShape {
            operation: "Example".to_owned(),
            method: "example".to_owned(),
            sdk_type: "aws_sdk_ec2::operation::example::ExampleInput".to_owned(),
            fields: vec![FieldModel {
                id: 71,
                name: "Node".to_owned(),
                sdk_name: Some("node".to_owned()),
                sdk_field_name: "Node".to_owned(),
                sdk_field_optional: true,
                sdk_storage_type: shape_ref.sdk_type.clone(),
                sdk_variant_name: None,
                sdk_variant_payload_type: None,
                shape: shape_ref.clone(),
                required: false,
            }],
        };
        let shape = ShapeModel {
            name: shape_ref.name.clone(),
            kind: shape_ref.kind.clone(),
            sdk_type: shape_ref.sdk_type.clone(),
            streaming: false,
            build_fallible: false,
            members: vec![FieldModel {
                id: 72,
                name: "Child".to_owned(),
                sdk_name: Some("child".to_owned()),
                sdk_field_name: "Child".to_owned(),
                sdk_field_optional: true,
                sdk_storage_type: shape_ref.sdk_type.clone(),
                sdk_variant_name: None,
                sdk_variant_payload_type: None,
                shape: shape_ref,
                required: false,
            }],
            member: None,
            key: None,
            value: None,
            enum_values: Vec::new(),
        };
        let source = emitted_source(&input, &[shape]).expect("emits recursive setter");
        assert_eq!(
            source
                .matches(&format!("fn {}(", converter("example#Recursive")))
                .count(),
            1
        );
    }
}
