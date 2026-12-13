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
    if let [field] = input.fields.as_slice()
        && let Some(setter) = field.sdk_name.as_deref()
        && let [shape] = reachable.as_slice()
        && shape.kind == "string"
        && shape.sdk_type == "String"
        && !shape.deprecated
        && !is_boxed(&field.sdk_storage_type)
        && !has_datetime_storage(&field.sdk_storage_type)
    {
        let missing = if field.required {
            format!(
                "return Err(inventory_sdk_runtime::SdkServiceError::invalid_input({:?}))",
                format!("missing required field {}", field.name)
            )
        } else {
            "builder".to_owned()
        };
        return Ok(InputEmission {
            support_source: String::new(),
            setter_source: format!(
                "let builder = match inventory_sdk_runtime::operation_text_input(input, {}, {:?})? {{ Some(value) => builder.set_{setter}(Some(value)), None => {missing}, }};",
                field.id, shape.name
            ),
            support_files: Vec::new(),
        });
    }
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
    let (support_source, support_files) = if input.fields.is_empty() {
        (String::new(), Vec::new())
    } else {
        emit_support(&input.method, has_document, converters)?
    };
    let validation = input_validation(&input.fields);
    let setter_source = if input.fields.is_empty() {
        format!("{validation};")
    } else {
        format!("let fields = {validation};\n{setters}")
    };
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
        .filter(|field| field_uses_converter(field))
        .map(|field| field.shape.name.clone())
        .collect::<BTreeSet<_>>();
    let bound = input.fields.len().saturating_add(shapes.len());
    let (_, _, reachable, failure) = (0..bound).fold(
        (pending, BTreeSet::new(), Vec::new(), None),
        |(mut pending, mut visited, mut reachable, mut failure), _| {
            if failure.is_some() {
                return (pending, visited, reachable, failure);
            }
            if let Some(name) = pending.pop_first()
                && visited.insert(name.clone())
            {
                match shapes.iter().find(|shape| shape.name == name) {
                    Some(shape) => {
                        shape
                            .members
                            .iter()
                            .filter(|field| match shape.kind.as_str() {
                                "structure" => field_uses_converter(field),
                                "union" => field.sdk_variant_payload_type.is_some(),
                                _ => false,
                            })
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
            (pending, visited, reachable, failure)
        },
    );
    match failure {
        Some(error) => Err(error),
        None => Ok(reachable),
    }
}

fn input_validation(fields: &[FieldModel]) -> String {
    if fields.len() < 8 {
        let ids = field_ids(fields);
        return format!("inventory_sdk_runtime::operation_input_fields(&input, &[{ids}])?");
    }
    let mut ids = fields.iter().map(|field| field.id).collect::<Vec<_>>();
    ids.sort_unstable();
    let ids = ids
        .into_iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("inventory_sdk_runtime::operation_input_fields_sorted(&input, &[{ids}])?")
}

fn field_ids(fields: &[FieldModel]) -> String {
    fields
        .iter()
        .map(|field| field.id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}
fn field_uses_converter(field: &FieldModel) -> bool {
    field.sdk_name.is_some()
        && !(field.shape.kind == "string" && has_datetime_storage(&field.sdk_storage_type))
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
    let converted = if field.shape.kind == "string" && has_datetime_storage(&field.sdk_storage_type)
    {
        format!(
            "match field_value {{ inventory_core::record::Value::Text(value) => aws_smithy_types::DateTime::from_str(value.as_str(), aws_smithy_types::date_time::Format::HttpDate).map_err(|error| input_value_error(error.to_string()))?, _ => return Err(input_value_error({:?})), }}",
            field.shape.name
        )
    } else {
        format!(
            "convert_{}(field_value)?",
            converter_name(&field.shape.name)
        )
    };
    let payload = if is_boxed(&field.sdk_storage_type) {
        format!("Box::new({converted})")
    } else {
        converted
    };
    let missing = if field.required {
        format!(
            "None => return Err(input_value_error({:?})),",
            format!("missing required field {}", field.name)
        )
    } else {
        "None => builder,".to_owned()
    };
    Ok(format!(
        "let builder = match {lookup} {{ Some(field_value) => builder.set_{sdk_name}(Some({payload})), {missing} }};"
    ))
}
fn has_datetime_storage(storage: &str) -> bool {
    let storage = compact(storage);
    let inner = if is_option(&storage) {
        generic_argument(&storage)
    } else {
        Some(storage.as_str())
    };
    inner.is_some_and(|ty| type_base(ty) == "DateTime")
}

fn emit_converter(shape: &ShapeModel) -> Result<String, CodegenError> {
    let deprecated = shape.deprecated
        || shape
            .members
            .iter()
            .any(|field| field.setter_deprecated && field.sdk_name.is_some());
    let deprecation = if deprecated {
        "#[expect(deprecated, reason = \"AWS marks this API deprecated; inventory still exercises it\")]\n"
    } else {
        ""
    };
    let body = match shape.kind.as_str() {
        "string" => match_body(shape, "Text", "String::from(value.as_str())"),
        "enum" => match_body(
            shape,
            "Text",
            &format!("{}::from(value.as_str())", shape.sdk_type),
        ),
        "boolean" => match_body(shape, "Bool", "*value"),
        "byte" | "short" | "integer" | "long" if shape.sdk_type == "i64" => {
            match_body(shape, "Int", "*value")
        }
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
        "unit" => format!(
            "match value {{ inventory_core::record::Value::Null => Ok(()), _ => Err(input_value_error({:?})) }}",
            shape.name
        ),
        "list" => list_body(shape)?,
        "map" => map_body(shape)?,
        "structure" => structure_body(shape)?,
        "union" => union_body(shape)?,
        "document" => "convert_document_value(value)".to_owned(),
        kind => return Err(unsupported(&shape.name, kind)),
    };
    let name = converter_name(&shape.name);
    // Nested generic targets (e.g. Vec<HashMap<String, HashMap<..>>>) trip
    // clippy::type_complexity in the Result signature; name them instead.
    // The alias trails the fn so callers' visibility prefixes still land on it.
    if shape.sdk_type.matches('<').count() >= 2 {
        let alias = format!("Converted{}", name.replace('_', ""));
        return Ok(format!(
            "{deprecation}fn convert_{name}(value: &inventory_core::record::Value) -> Result<{alias}, inventory_sdk_runtime::SdkServiceError> {{ {body} }}\ntype {alias} = {};",
            shape.sdk_type
        ));
    }
    Ok(format!(
        "{deprecation}fn convert_{name}(value: &inventory_core::record::Value) -> Result<{}, inventory_sdk_runtime::SdkServiceError> {{ {body} }}",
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
    let name = &shape.name;
    let (from_float, from_int) = match shape.sdk_type.as_str() {
        "f64" => (
            format!(
                "{{ let number = value.to_f64(); if number.is_finite() {{ Ok(number) }} else {{ Err(input_value_error({name:?})) }} }}"
            ),
            format!(
                "inventory_sdk_runtime::exact_f64(*value).ok_or_else(|| input_value_error({name:?}))"
            ),
        ),
        "f32" => (
            format!(
                "inventory_sdk_runtime::narrow_f32(value.to_f64()).ok_or_else(|| input_value_error({name:?}))"
            ),
            format!(
                "inventory_sdk_runtime::exact_f32(*value).ok_or_else(|| input_value_error({name:?}))"
            ),
        ),
        kind => return Err(unsupported(name, kind)),
    };
    Ok(format!(
        "match value {{ inventory_core::record::Value::Float(value) => {from_float}, inventory_core::record::Value::Int(value) => {from_int}, _ => Err(input_value_error({name:?})) }}"
    ))
}

fn list_body(shape: &ShapeModel) -> Result<String, CodegenError> {
    let member = shape
        .member
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "list member missing"))?;
    let convert = format!("convert_{}", converter_name(&member.name));
    let mapper = if sparse_list(&shape.sdk_type) {
        format!("|value| {}", element_expression(&convert, true))
    } else {
        convert
    };
    Ok(format!(
        "match value {{ inventory_core::record::Value::List(values) => values.iter().map({mapper}).collect::<Result<{}, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error({:?})) }}",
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
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("_");
    let encoded = name.bytes().fold(
        String::with_capacity(name.len().saturating_mul(2)),
        |mut encoded, byte| {
            encoded.push_str(&format!("{byte:02x}"));
            encoded
        },
    );
    if readable.is_empty() {
        format!("{encoded}_{}", name.len())
    } else {
        format!("{readable}_{encoded}_{}", name.len())
    }
}

fn compact(ty: &str) -> String {
    ty.chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

/// Base identifier of a token path: `::a::b::Name<T>` -> `Name`.
fn type_base(ty: &str) -> &str {
    let base = ty.split_once('<').map_or(ty, |(base, _)| base);
    match base.rsplit("::").next() {
        Some(seg) => seg,
        None => base,
    }
}

fn generic_argument(ty: &str) -> Option<&str> {
    ty.split_once('<')
        .map(|(_, arguments)| match arguments.strip_suffix('>') {
            Some(inner) => inner,
            None => arguments,
        })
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
mod tests;
