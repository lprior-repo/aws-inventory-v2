use super::deprecation_attribute;
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{CodegenError, FieldModel, OperationModel, ServiceModel, ShapeModel};

const MAX_HELPER_MODULE_LINES: usize = 850;
const DOCUMENT_HELPER_LINES: usize = 24;
const STRUCTURE_CHUNK_FIELDS: usize = 100;
const UNION_CHUNK_VARIANTS: usize = 60;

struct HelperGroup {
    module: String,
    shapes: Vec<ShapeModel>,
}

struct HelperPlan {
    groups: Vec<HelperGroup>,
    modules_by_shape: BTreeMap<String, String>,
    helper_names_by_shape: BTreeMap<String, String>,
    shape_chunk_modules_by_shape: BTreeMap<String, Vec<String>>,
    context_shapes: BTreeSet<String>,
    document_module: Option<String>,
}

pub(super) fn emit_operation_conversion(
    service: &ServiceModel,
    operation: &OperationModel,
) -> Result<String, CodegenError> {
    let plan = helper_plan(service)?;
    validate_root_fields(&operation.output.fields)?;
    validate_excluded_fields(operation)?;
    operation.output.fields.iter().try_for_each(|field| {
        if plan.modules_by_shape.contains_key(&field.shape.name) || is_string_field(field) {
            Ok(())
        } else {
            Err(unsupported(
                &field.shape.name,
                "shape missing from output helper plan",
            ))
        }
    })?;
    emit_operation(operation, &plan)
}

pub(super) fn emit_service_helpers(
    service: &ServiceModel,
) -> Result<Vec<(String, String)>, CodegenError> {
    let plan = helper_plan(service)?;
    let mut helpers = plan
        .groups
        .iter()
        .map(|group| emit_helper_group(group, &plan))
        .collect::<Result<Vec<_>, _>>()?;
    helpers.extend(emit_shape_chunks(&plan)?);
    Ok(helpers)
}

fn validate_excluded_fields(operation: &OperationModel) -> Result<(), CodegenError> {
    operation.excluded_fields.iter().try_for_each(|field| {
        if *field == 0 {
            Err(unsupported(
                &operation.operation,
                "zero catalog excluded field ID",
            ))
        } else {
            Ok(())
        }
    })
}
fn helper_plan(service: &ServiceModel) -> Result<HelperPlan, CodegenError> {
    let roots = service
        .operations
        .iter()
        .flat_map(|operation| operation.output.fields.iter().cloned())
        .filter(|field| !is_string_field(field))
        .collect::<Vec<_>>();
    let shapes = reachable_shapes(service, &roots)?;
    let context_shapes = context_shapes(&shapes);
    shapes.values().try_for_each(validate_shape)?;
    let helper_names_by_shape = shapes
        .keys()
        .enumerate()
        .map(|(index, name)| (name.clone(), format!("convert_shape_{index:04}")))
        .collect();
    let shape_chunk_modules_by_shape = shape_chunk_modules(&shapes)?;
    let grouping = shapes
        .values()
        .try_fold(GroupBuilder::default(), |group, shape| group.push(shape))?;
    let (groups, document_module) = grouping.finish();
    let modules_by_shape = groups
        .iter()
        .flat_map(|group| {
            group
                .shapes
                .iter()
                .map(|shape| (shape.name.clone(), group.module.clone()))
        })
        .collect();
    Ok(HelperPlan {
        groups,
        modules_by_shape,
        helper_names_by_shape,
        shape_chunk_modules_by_shape,
        context_shapes,
        document_module,
    })
}
fn context_shapes(shapes: &BTreeMap<String, ShapeModel>) -> BTreeSet<String> {
    let initial = shapes
        .values()
        .filter(|shape| {
            shape.kind == "union" || (shape.kind == "structure" && !shape.members.is_empty())
        })
        .map(|shape| shape.name.clone())
        .collect::<BTreeSet<_>>();
    (0..shapes.len()).fold(initial, |mut contexts, _| {
        let newly_contextual = shapes
            .values()
            .filter(|shape| {
                let child = match shape.kind.as_str() {
                    "list" => shape.member.as_ref(),
                    "map" => shape.value.as_ref(),
                    _ => None,
                };
                child.is_some_and(|reference| contexts.contains(&reference.name))
            })
            .map(|shape| shape.name.clone())
            .collect::<Vec<_>>();
        newly_contextual.iter().for_each(|name| {
            contexts.insert(name.clone());
        });
        contexts
    })
}

#[derive(Default)]
struct GroupBuilder {
    groups: Vec<HelperGroup>,
    current: Vec<ShapeModel>,
    current_lines: usize,
    document_module: Option<String>,
}

impl GroupBuilder {
    fn push(mut self, shape: &ShapeModel) -> Result<Self, CodegenError> {
        let lines = shape_line_budget(shape)?;
        let document_lines = if shape.kind == "document" && self.document_module.is_none() {
            DOCUMENT_HELPER_LINES
        } else {
            0
        };
        let required = lines
            .checked_add(document_lines)
            .ok_or_else(|| unsupported(&shape.name, "helper line budget overflow"))?;
        if required > MAX_HELPER_MODULE_LINES {
            return Err(unsupported(
                &shape.name,
                "converter exceeds generated module line limit",
            ));
        }
        let next = self
            .current_lines
            .checked_add(required)
            .ok_or_else(|| unsupported(&shape.name, "helper line budget overflow"))?;
        if next > MAX_HELPER_MODULE_LINES {
            self.finish_current();
        }
        if shape.kind == "document" && self.document_module.is_none() {
            self.document_module = Some(module_name(self.groups.len()));
        }
        self.current.push(shape.clone());
        self.current_lines = self
            .current_lines
            .checked_add(required)
            .ok_or_else(|| unsupported(&shape.name, "helper line budget overflow"))?;
        Ok(self)
    }

    fn finish(mut self) -> (Vec<HelperGroup>, Option<String>) {
        self.finish_current();
        (self.groups, self.document_module)
    }

    fn finish_current(&mut self) {
        if !self.current.is_empty() {
            self.groups.push(HelperGroup {
                module: module_name(self.groups.len()),
                shapes: std::mem::take(&mut self.current),
            });
            self.current_lines = 0;
        }
    }
}

fn shape_line_budget(shape: &ShapeModel) -> Result<usize, CodegenError> {
    let budget = shape_content_line_budget(shape)?;
    if shape_needs_chunks(shape, budget) {
        Ok(24)
    } else {
        Ok(budget)
    }
}

fn shape_content_line_budget(shape: &ShapeModel) -> Result<usize, CodegenError> {
    let members = match shape.kind.as_str() {
        "structure" => shape
            .members
            .iter()
            .try_fold(0usize, |count, field| {
                count.checked_add(if field.sdk_field_optional { 6 } else { 5 })
            })
            .and_then(|count| {
                count.checked_add(
                    if shape.members.iter().any(|field| !is_string_field(field)) {
                        1
                    } else {
                        0
                    },
                )
            }),
        "union" => shape.members.len().checked_mul(12),
        _ => Some(0),
    }
    .ok_or_else(|| unsupported(&shape.name, "shape line budget overflow"))?;
    10usize
        .checked_add(members)
        .ok_or_else(|| unsupported(&shape.name, "shape line budget overflow"))
}

fn shape_needs_chunks(shape: &ShapeModel, budget: usize) -> bool {
    matches!(shape.kind.as_str(), "structure" | "union")
        && budget > MAX_HELPER_MODULE_LINES - DOCUMENT_HELPER_LINES
}

fn shape_chunk_modules(
    shapes: &BTreeMap<String, ShapeModel>,
) -> Result<BTreeMap<String, Vec<String>>, CodegenError> {
    shapes.iter().enumerate().try_fold(
        BTreeMap::new(),
        |mut modules, (shape_index, (name, shape))| {
            let budget = shape_content_line_budget(shape)?;
            if shape_needs_chunks(shape, budget) {
                let size = shape_chunk_size(shape)?;
                let chunk_modules = shape
                    .members
                    .chunks(size)
                    .enumerate()
                    .map(|(chunk_index, _)| {
                        format!("output_shape_chunks_{shape_index:04}_{chunk_index:03}")
                    })
                    .collect();
                modules.insert(name.clone(), chunk_modules);
            }
            Ok(modules)
        },
    )
}

fn shape_chunk_size(shape: &ShapeModel) -> Result<usize, CodegenError> {
    match shape.kind.as_str() {
        "structure" => Ok(STRUCTURE_CHUNK_FIELDS),
        "union" => Ok(UNION_CHUNK_VARIANTS),
        _ => Err(unsupported(
            &shape.name,
            "shape does not support chunked emission",
        )),
    }
}

fn module_name(index: usize) -> String {
    format!("output_shapes_{index:03}")
}

fn validate_shape(shape: &ShapeModel) -> Result<(), CodegenError> {
    match shape.kind.as_str() {
        "structure" => validate_root_fields(&shape.members),
        "union" if shape.members.is_empty() => Err(unsupported(&shape.name, "empty union")),
        "union" => validate_root_fields(&shape.members),
        "list" if shape.member.is_none() => Err(unsupported(&shape.name, "list without member")),
        "map" if shape.key.is_none() => Err(unsupported(&shape.name, "map without key")),
        "map" if shape.value.is_none() => Err(unsupported(&shape.name, "map without value")),
        "map"
            if shape
                .key
                .as_ref()
                .is_some_and(|key| !matches!(key.kind.as_str(), "string" | "enum")) =>
        {
            Err(unsupported(&shape.name, "non-string map key"))
        }
        "list" | "map" | "unit" | "string" | "enum" | "byte" | "short" | "integer" | "int"
        | "long" | "float" | "double" | "boolean" | "bool" | "blob" | "timestamp" | "document" => {
            Ok(())
        }
        kind => Err(unsupported(&shape.name, kind)),
    }
}

fn emit_helper_group(
    group: &HelperGroup,
    plan: &HelperPlan,
) -> Result<(String, String), CodegenError> {
    let mut source = String::new();
    group.shapes.iter().try_for_each(|shape| {
        source.push_str(&emit_shape(shape, plan)?);
        Ok::<(), CodegenError>(())
    })?;
    if plan.document_module.as_deref() == Some(group.module.as_str()) {
        source.push_str(&document_converter());
    }
    if source.lines().count() > MAX_HELPER_MODULE_LINES {
        return Err(unsupported(
            group.shapes.first().map_or("", |shape| shape.name.as_str()),
            "generated output helper module exceeds line limit",
        ));
    }
    Ok((group.module.clone(), source))
}
fn emit_shape_chunks(plan: &HelperPlan) -> Result<Vec<(String, String)>, CodegenError> {
    plan.shape_chunk_modules_by_shape
        .iter()
        .flat_map(|(shape_name, modules)| {
            modules
                .iter()
                .enumerate()
                .map(move |(index, module)| (shape_name, index, module))
        })
        .map(|(shape_name, index, module)| {
            let shape = plan
                .groups
                .iter()
                .flat_map(|group| group.shapes.iter())
                .find(|shape| shape.name == *shape_name)
                .ok_or_else(|| {
                    unsupported(shape_name, "chunked shape missing from helper groups")
                })?;
            let size = shape_chunk_size(shape)?;
            let members = shape
                .members
                .chunks(size)
                .nth(index)
                .ok_or_else(|| unsupported(shape_name, "shape helper chunk missing"))?;
            let source = emit_shape_chunk(shape, members, plan)?;
            if source.lines().count() > MAX_HELPER_MODULE_LINES {
                return Err(unsupported(
                    shape_name,
                    "generated shape chunk exceeds line limit",
                ));
            }
            Ok((module.clone(), source))
        })
        .collect()
}

fn emit_shape_chunk(
    shape: &ShapeModel,
    members: &[FieldModel],
    plan: &HelperPlan,
) -> Result<String, CodegenError> {
    match shape.kind.as_str() {
        "structure" => emit_structure_chunk(shape, members, plan),
        "union" => emit_union_chunk(shape, members, plan),
        _ => Err(unsupported(&shape.name, "unsupported helper chunk kind")),
    }
}

fn emit_operation(operation: &OperationModel, plan: &HelperPlan) -> Result<String, CodegenError> {
    let has_fields = !operation.output.fields.is_empty();
    let deprecated = operation.output.deprecated && has_fields
        || operation.output.fields.iter().any(|field| field.deprecated);
    let deprecation = deprecation_attribute(deprecated);
    let excluded_fields = format!("&{:?}", operation.excluded_fields);
    let has_presence =
        !operation.snapshot_source_fields.is_empty() || operation.completion_flag_field.is_some();
    let fields = &operation.output.fields;
    if !has_presence
        && (1..=16).contains(&fields.len())
        && fields
            .iter()
            .all(|f| f.sdk_field_optional && is_string_field(f))
        && fields.iter().is_sorted_by(|a, b| a.id < b.id)
    {
        // Flat text responses have no nested conversion, depth or wire-presence
        // decisions. Borrow from the SDK output until the encoder returns.
        let mut source = format!(
            "{deprecation}pub(super) fn convert_{}(output: &{}, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {{\n    let excluded_fields: &[u32] = {excluded_fields};\n    inventory_core::record::Record::encode_text_fields(&[\n",
            operation.method, operation.output.sdk_type
        );
        for field in fields {
            let field_id = field_id_expression(field)?;
            source.push_str(&format!(
                "        {{ let id = {field_id}; (id, output.{}.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) }},\n",
                field.sdk_field_name
            ));
        }
        source.push_str(
            "    ]).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)\n}\n\n",
        );
        return Ok(source);
    }
    let presence_parameter = if has_presence {
        ", presence: &inventory_sdk_runtime::WirePresence"
    } else {
        ""
    };
    let mut source = if has_fields {
        format!(
            "{deprecation}pub(super) fn convert_{}(output: &{}, exclusions: &inventory_core::record::MemberExclusions{presence_parameter}) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {{\n    let excluded_fields: &[u32] = {excluded_fields};\n    let mut fields = std::collections::BTreeMap::new();\n",
            operation.method, operation.output.sdk_type
        )
    } else {
        format!(
            "{deprecation}pub(super) fn convert_{}() -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {{\n    let fields = std::collections::BTreeMap::new();\n",
            operation.method
        )
    };
    operation.output.fields.iter().try_for_each(|field| {
        let has_wire_presence = operation.snapshot_source_fields.contains(&field.name)
            || operation.completion_flag_field.as_ref() == Some(&field.name);
        let mut field_source = String::new();
        let indent = if has_wire_presence { 2 } else { 1 };
        emit_field(
            field,
            "output",
            "fields",
            indent,
            true,
            plan,
            &mut field_source,
        )?;
        if has_wire_presence {
            let wire_name = if operation.completion_flag_field.as_ref() == Some(&field.name) {
                operation
                    .completion_wire_field
                    .as_deref()
                    .unwrap_or(&field.name)
            } else {
                operation
                    .snapshot_source_fields
                    .iter()
                    .position(|name| name == &field.name)
                    .and_then(|index| operation.snapshot_wire_fields.get(index))
                    .map(String::as_str)
                    .unwrap_or(&field.name)
            };
            source.push_str(&format!(
                "    if presence.contains({:?}) {{\n{field_source}    }}\n",
                wire_name
            ));
        } else {
            source.push_str(&field_source);
        }
        Ok::<(), CodegenError>(())
    })?;
    source.push_str(
        "    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)\n}\n\n",
    );
    Ok(source)
}

fn emit_shape(shape: &ShapeModel, plan: &HelperPlan) -> Result<String, CodegenError> {
    let function = plan
        .helper_names_by_shape
        .get(&shape.name)
        .ok_or_else(|| unsupported(&shape.name, "shape helper name missing"))?;
    let input_type = match shape.kind.as_str() {
        "list" => {
            let member = shape
                .member
                .as_ref()
                .ok_or_else(|| unsupported(&shape.name, "list without member"))?;
            if sparse_list(shape) {
                format!("[Option<{}>]", member.sdk_type)
            } else {
                format!("[{}]", member.sdk_type)
            }
        }
        "string" if shape.sdk_type == "String" => "str".to_owned(),
        _ => shape.sdk_type.clone(),
    };
    let context_parameters = if plan.context_shapes.contains(&shape.name) {
        ", exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]"
    } else {
        ""
    };
    let chunked = plan.shape_chunk_modules_by_shape.contains_key(&shape.name);
    let deprecated =
        shape.deprecated || !chunked && shape.members.iter().any(|field| field.deprecated);
    let deprecation = deprecation_attribute(deprecated);
    let value_parameter =
        if shape.kind == "unit" || shape.kind == "structure" && shape.members.is_empty() {
            "_value"
        } else {
            "value"
        };
    let mut source = format!(
        "{deprecation}pub(crate) fn {function}({value_parameter}: &{input_type}, depth: usize{context_parameters}) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {{\n\
         \x20   if depth > inventory_core::record::MAX_DEPTH {{\n\
         \x20       return Err(inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting exceeds record depth limit\"));\n\
         \x20   }}\n",
    );
    match shape.kind.as_str() {
        "structure" => emit_structure(shape, plan, &mut source)?,
        "union" => emit_union(shape, plan, &mut source)?,
        "list" => emit_list(shape, plan, &mut source)?,
        "map" => emit_map(shape, plan, &mut source)?,
        "unit" | "string" | "enum" | "byte" | "short" | "integer" | "int" | "long" | "float"
        | "double" | "boolean" | "bool" | "blob" | "timestamp" | "document" => {
            emit_scalar(shape, plan, &mut source)?;
        }
        other => return Err(unsupported(&shape.name, other)),
    }
    source.push_str("}\n\n");
    Ok(source)
}

fn emit_structure(
    shape: &ShapeModel,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    validate_root_fields(&shape.members)?;
    if let Some(modules) = plan.shape_chunk_modules_by_shape.get(&shape.name) {
        return emit_chunked_structure(shape, modules, source);
    }
    if shape.members.is_empty() {
        source.push_str("    let fields = std::collections::BTreeMap::new();\n");
    } else {
        source.push_str("    let mut fields = std::collections::BTreeMap::new();\n");
    }
    if shape.members.iter().any(|field| !is_string_field(field)) {
        source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    }
    shape
        .members
        .iter()
        .try_for_each(|field| emit_field(field, "value", "fields", 1, false, plan, source))?;
    source.push_str("    Ok(inventory_core::record::Value::Map(fields))\n");
    Ok(())
}

fn emit_chunked_structure(
    shape: &ShapeModel,
    modules: &[String],
    source: &mut String,
) -> Result<(), CodegenError> {
    source.push_str("    let mut fields = std::collections::BTreeMap::new();\n");
    let has_nested = shape.members.iter().any(|field| !is_string_field(field));
    if has_nested {
        source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    }
    let chunk_size = shape_chunk_size(shape)?;
    modules.iter().enumerate().try_for_each(|(index, module)| {
        let members = shape
            .members
            .chunks(chunk_size)
            .nth(index)
            .ok_or_else(|| unsupported(&shape.name, "structure helper chunk missing"))?;
        let depth = if members.iter().any(|field| !is_string_field(field)) {
            ", next_depth"
        } else {
            ""
        };
        source.push_str(&format!(
            "    super::{module}::insert_fields(value, &mut fields{depth}, exclusions, excluded_fields)?;\n"
        ));
        Ok::<(), CodegenError>(())
    })?;
    source.push_str("    Ok(inventory_core::record::Value::Map(fields))\n");
    Ok(())
}

fn emit_structure_chunk(
    shape: &ShapeModel,
    members: &[FieldModel],
    plan: &HelperPlan,
) -> Result<String, CodegenError> {
    let chunk_has_depth = members.iter().any(|field| !is_string_field(field));
    let depth_parameter = if chunk_has_depth {
        ", next_depth: usize"
    } else {
        ""
    };
    let deprecation =
        deprecation_attribute(shape.deprecated || members.iter().any(|field| field.deprecated));
    let mut source = format!(
        "{deprecation}pub(crate) fn insert_fields(value: &{}, fields: &mut std::collections::BTreeMap<inventory_core::record::Key, inventory_core::record::Value>{depth_parameter}, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<(), inventory_sdk_runtime::SdkServiceError> {{\n",
        shape.sdk_type
    );
    members
        .iter()
        .try_for_each(|field| emit_field(field, "value", "fields", 1, false, plan, &mut source))?;
    source.push_str("    Ok(())\n}\n");
    Ok(source)
}

fn emit_union(
    shape: &ShapeModel,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    if shape.members.is_empty() {
        return Err(unsupported(&shape.name, "empty union"));
    }
    if let Some(modules) = plan.shape_chunk_modules_by_shape.get(&shape.name) {
        return emit_chunked_union(shape, modules, source);
    }
    source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    source.push_str("    match value {\n");
    shape.members.iter().try_for_each(|field| {
        source.push_str(&emit_union_arm(shape, field, plan, false)?);
        Ok::<(), CodegenError>(())
    })?;
    source.push_str(&format!(
        "        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input({:?})),\n    }}\n",
        format!("unknown union variant in {}", shape.name)
    ));
    Ok(())
}

fn emit_chunked_union(
    shape: &ShapeModel,
    modules: &[String],
    source: &mut String,
) -> Result<(), CodegenError> {
    source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    modules.iter().try_for_each(|module| {
        source.push_str(&format!(
            "    if let Some(converted) = super::{module}::convert(value, next_depth, exclusions, excluded_fields)? {{ return Ok(converted); }}\n"
        ));
        Ok::<(), CodegenError>(())
    })?;
    source.push_str(&format!(
        "    Err(inventory_sdk_runtime::SdkServiceError::invalid_input({:?}))\n",
        format!("unknown union variant in {}", shape.name)
    ));
    Ok(())
}

fn emit_union_chunk(
    shape: &ShapeModel,
    members: &[FieldModel],
    plan: &HelperPlan,
) -> Result<String, CodegenError> {
    let deprecation =
        deprecation_attribute(shape.deprecated || members.iter().any(|field| field.deprecated));
    let mut source = format!(
        "{deprecation}pub(crate) fn convert(value: &{}, next_depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<Option<inventory_core::record::Value>, inventory_sdk_runtime::SdkServiceError> {{\n    match value {{\n",
        shape.sdk_type
    );
    members.iter().try_for_each(|field| {
        source.push_str(&emit_union_arm(shape, field, plan, true)?);
        Ok::<(), CodegenError>(())
    })?;
    source.push_str("        _ => Ok(None),\n    }\n}\n");
    Ok(source)
}

fn emit_union_arm(
    shape: &ShapeModel,
    field: &FieldModel,
    plan: &HelperPlan,
    chunked: bool,
) -> Result<String, CodegenError> {
    let variant = field
        .sdk_variant_name
        .as_deref()
        .ok_or_else(|| unsupported(&field.name, "SDK union variant missing"))?;
    let has_payload = field.sdk_variant_payload_type.is_some();
    let pattern = if has_payload {
        format!("{}::{variant}(member)", shape.sdk_type)
    } else {
        format!("{}::{variant}", shape.sdk_type)
    };
    let member_setup = if has_payload {
        ""
    } else {
        "             \x20           let member = ();\n"
    };
    let member = if has_payload { "member" } else { "&member" };
    let converter = helper_converter(plan, &field.shape.name)?;
    let field_id = field_id_expression(field)?;
    let context_args = context_arguments(plan, &field.shape.name, "exclusions", "excluded_fields");
    let result = union_arm_result(&converter, "field_id", member, &context_args, chunked);
    let excluded = if chunked {
        "Ok(Some(inventory_core::record::Value::Map(std::collections::BTreeMap::new())))"
    } else {
        "Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))"
    };
    Ok(format!(
        "        {pattern} => {{\n\
             \x20           let field_id = {field_id};\n\
             \x20           if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {{\n\
             \x20               {excluded}\n\
             \x20           }} else {{\n\
{member_setup}             \x20           {result}\n\
             \x20           }}\n\
             \x20       }},\n"
    ))
}

fn union_arm_result(
    converter: &str,
    field_id: &str,
    member: &str,
    context_args: &str,
    chunked: bool,
) -> String {
    let map = format!(
        "inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field({field_id}), {converter}({member}, next_depth{context_args})?)]))"
    );
    if chunked {
        format!("Ok(Some({map}))")
    } else {
        format!("Ok({map})")
    }
}

fn emit_list(
    shape: &ShapeModel,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    let member = shape
        .member
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "list without member"))?;
    source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    let converter = helper_converter(plan, &member.name)?;
    let context_args = context_arguments(plan, &member.name, "exclusions", "excluded_fields");
    if sparse_list(shape) {
        source.push_str(&format!(
            "    Ok(inventory_core::record::Value::List(value.iter().map(|item| match item {{ Some(item) => {converter}(item, next_depth{context_args}), None => Ok(inventory_core::record::Value::Null) }}).collect::<Result<Vec<_>, _>>()?))\n"
        ));
    } else {
        source.push_str(&format!(
            "    Ok(inventory_core::record::Value::List(value.iter().map(|item| {converter}(item, next_depth{context_args})).collect::<Result<Vec<_>, _>>()?))\n"
        ));
    }
    Ok(())
}

fn emit_map(
    shape: &ShapeModel,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    let key = shape
        .key
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "map without key"))?;
    let value = shape
        .value
        .as_ref()
        .ok_or_else(|| unsupported(&shape.name, "map without value"))?;
    if !matches!(key.kind.as_str(), "string" | "enum") {
        return Err(unsupported(&shape.name, "non-string map key"));
    }
    let key_value = if key.kind == "enum" {
        "key.as_str().to_owned()"
    } else {
        "key.clone()"
    };
    source.push_str("    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"output nesting depth overflow\"))?;\n");
    let converter = helper_converter(plan, &value.name)?;
    let context_args = context_arguments(plan, &value.name, "exclusions", "excluded_fields");
    if sparse_map(shape) {
        source.push_str(&format!(
            "    Ok(inventory_core::record::Value::Map(value.iter().map(|(key, item)| Ok((inventory_core::record::Key::Name({key_value}), match item {{ Some(item) => {converter}(item, next_depth{context_args})?, None => inventory_core::record::Value::Null }}))).collect::<Result<std::collections::BTreeMap<_, _>, inventory_sdk_runtime::SdkServiceError>>()?))\n"
        ));
    } else {
        source.push_str(&format!(
            "    Ok(inventory_core::record::Value::Map(value.iter().map(|(key, item)| Ok((inventory_core::record::Key::Name({key_value}), {converter}(item, next_depth{context_args})?))).collect::<Result<std::collections::BTreeMap<_, _>, inventory_sdk_runtime::SdkServiceError>>()?))\n"
        ));
    }
    Ok(())
}

fn emit_scalar(
    shape: &ShapeModel,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    if shape.kind == "document" {
        let module = plan
            .document_module
            .as_deref()
            .ok_or_else(|| unsupported(&shape.name, "document converter module missing"))?;
        source.push_str(&format!(
            "    super::{module}::convert_document(value, depth)\n"
        ));
        return Ok(());
    }
    if shape.kind == "unit" {
        source.push_str("    Ok(inventory_core::record::Value::Null)\n");
        return Ok(());
    }

    let expression = match shape.kind.as_str() {
        "string" if shape.sdk_type == "String" => {
            "inventory_core::record::Value::Text(value.to_owned())".to_owned()
        }
        "string" | "enum" => {
            "inventory_core::record::Value::Text(value.as_str().to_owned())".to_owned()
        }
        "boolean" | "bool" => "inventory_core::record::Value::Bool(*value)".to_owned(),
        "byte" | "short" | "integer" | "int" => "inventory_core::record::Value::Int(i64::from(*value))".to_owned(),
        "long" => "inventory_core::record::Value::Int(*value)".to_owned(),
        "float" => "inventory_core::record::Value::Float(inventory_core::record::Float::new(f64::from(*value)))".to_owned(),
        "double" => "inventory_core::record::Value::Float(inventory_core::record::Float::new(*value))".to_owned(),
        "blob" => "inventory_core::record::Value::Bytes(value.as_ref().to_vec())".to_owned(),
        "timestamp" => "inventory_core::record::Value::Time(inventory_core::record::Time::new(value.secs(), value.subsec_nanos()).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)".to_owned(),
        kind => return Err(unsupported(&shape.name, kind)),
    };
    source.push_str(&format!("    Ok({expression})\n"));
    Ok(())
}

fn field_id_expression(field: &FieldModel) -> Result<String, CodegenError> {
    if field.id == 0 {
        return Err(unsupported(&field.name, "zero catalog field ID"));
    }
    Ok(format!(
        "inventory_core::record::FieldId::new({}).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?",
        field.id
    ))
}

fn field_key(field: &FieldModel) -> Result<String, CodegenError> {
    Ok(format!(
        "inventory_core::record::Key::Field({})",
        field_id_expression(field)?
    ))
}
fn emit_field(
    field: &FieldModel,
    parent: &str,
    fields: &str,
    indent: usize,
    operation_module: bool,
    plan: &HelperPlan,
    source: &mut String,
) -> Result<(), CodegenError> {
    let indent = "    ".repeat(indent);
    let field_id = field_id_expression(field)?;
    let caller_exclusions = "exclusions";
    let operation_exclusions = "excluded_fields";
    let key = "inventory_core::record::Key::Field(field_id)";
    let value = field_value(
        field,
        operation_module,
        caller_exclusions,
        operation_exclusions,
        plan,
    )?;
    if field.sdk_field_optional {
        source.push_str(&format!(
            "{indent}let field_id = {field_id};\n{indent}if let Some(member) = {parent}.{}.as_ref().filter(|_| !{caller_exclusions}.contains(field_id) && !{operation_exclusions}.contains(&field_id.value())) {{\n{indent}    {fields}.extend(std::iter::once(({key}, {value})));\n{indent}}}\n",
            field.sdk_field_name
        ));
    } else {
        source.push_str(&format!(
            "{indent}let field_id = {field_id};\n{indent}if !{caller_exclusions}.contains(field_id) && !{operation_exclusions}.contains(&field_id.value()) {{\n{indent}    let member = &{parent}.{};\n{indent}    {fields}.extend(std::iter::once(({key}, {value})));\n{indent}}}\n",
            field.sdk_field_name
        ));
    }
    Ok(())
}

fn field_value(
    field: &FieldModel,
    operation_module: bool,
    caller_exclusions: &str,
    operation_exclusions: &str,
    plan: &HelperPlan,
) -> Result<String, CodegenError> {
    if is_string_field(field) {
        return Ok("inventory_core::record::Value::Text(member.to_owned())".to_owned());
    }
    let converter = if operation_module {
        let module = plan
            .modules_by_shape
            .get(&field.shape.name)
            .ok_or_else(|| {
                unsupported(&field.shape.name, "shape missing from output helper plan")
            })?;
        let helper = plan
            .helper_names_by_shape
            .get(&field.shape.name)
            .ok_or_else(|| unsupported(&field.shape.name, "shape helper name missing"))?;
        format!("super::shared::{module}::{helper}")
    } else {
        helper_converter(plan, &field.shape.name)?
    };
    let depth = if operation_module { "0" } else { "next_depth" };
    let context_args = context_arguments(
        plan,
        &field.shape.name,
        caller_exclusions,
        operation_exclusions,
    );
    Ok(format!("{converter}(member, {depth}{context_args})?"))
}

fn helper_converter(plan: &HelperPlan, shape: &str) -> Result<String, CodegenError> {
    let module = plan
        .modules_by_shape
        .get(shape)
        .ok_or_else(|| unsupported(shape, "shape missing from output helper plan"))?;
    let helper = plan
        .helper_names_by_shape
        .get(shape)
        .ok_or_else(|| unsupported(shape, "shape helper name missing"))?;
    Ok(format!("super::{module}::{helper}"))
}
fn context_arguments(
    plan: &HelperPlan,
    shape: &str,
    exclusions: &str,
    excluded_fields: &str,
) -> String {
    if plan.context_shapes.contains(shape) {
        format!(", {exclusions}, {excluded_fields}")
    } else {
        String::new()
    }
}

fn sparse_list(shape: &ShapeModel) -> bool {
    shape.sdk_type.starts_with("Vec<Option<")
}

fn sparse_map(shape: &ShapeModel) -> bool {
    shape
        .sdk_type
        .split_once(", ")
        .is_some_and(|(_, value_type)| value_type.starts_with("Option<"))
}

fn is_string_field(field: &FieldModel) -> bool {
    field.shape.kind == "string" && field.shape.sdk_type == "String"
}

fn validate_root_fields(fields: &[FieldModel]) -> Result<(), CodegenError> {
    fields
        .iter()
        .try_for_each(|field| field_key(field).map(|_| ()))
}

fn reachable_shapes(
    service: &ServiceModel,
    fields: &[FieldModel],
) -> Result<BTreeMap<String, ShapeModel>, CodegenError> {
    let registry = service
        .shapes
        .iter()
        .map(|shape| (shape.name.as_str(), shape))
        .collect::<std::collections::HashMap<_, _>>();
    let mut pending = fields
        .iter()
        .map(|field| field.shape.clone())
        .collect::<Vec<_>>();
    let mut selected = BTreeMap::new();
    while let Some(reference) = pending.pop() {
        if selected.contains_key(&reference.name) {
            continue;
        }
        let shape = registry
            .get(reference.name.as_str())
            .ok_or_else(|| unsupported(&reference.name, "shape missing from service registry"))?;
        let children = match shape.kind.as_str() {
            "structure" => shape
                .members
                .iter()
                .filter(|field| !is_string_field(field))
                .map(|field| field.shape.clone())
                .collect::<Vec<_>>(),
            "union" => shape
                .members
                .iter()
                .map(|field| field.shape.clone())
                .collect(),
            "list" => shape.member.iter().cloned().collect(),
            "map" => shape.value.iter().cloned().collect(),
            _ => Vec::new(),
        };
        pending.extend(children);
        selected.insert(shape.name.clone(), (*shape).clone());
    }
    Ok(selected)
}

fn unsupported(name: &str, kind: &str) -> CodegenError {
    CodegenError::UnsupportedShape {
        name: name.to_owned(),
        kind: kind.to_owned(),
    }
}

fn document_converter() -> String {
    let function = "convert_document";
    format!(
        "pub(super) fn {function}(value: &aws_smithy_types::Document, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {{\n\
         \x20   if depth > inventory_core::record::MAX_DEPTH {{\n\
         \x20       return Err(inventory_sdk_runtime::SdkServiceError::invalid_input(\"document nesting exceeds record depth limit\"));\n\
         \x20   }}\n\
         \x20   match value {{\n\
         \x20       aws_smithy_types::Document::Null => Ok(inventory_core::record::Value::Null),\n\
         \x20       aws_smithy_types::Document::Bool(value) => Ok(inventory_core::record::Value::Bool(*value)),\n\
         \x20       aws_smithy_types::Document::String(value) => Ok(inventory_core::record::Value::Text(value.clone())),\n\
         \x20       aws_smithy_types::Document::Number(aws_smithy_types::Number::PosInt(value)) => i64::try_from(*value).map(inventory_core::record::Value::Int).map_err(|_| inventory_sdk_runtime::SdkServiceError::invalid_input(\"document integer exceeds inventory range\")),\n\
         \x20       aws_smithy_types::Document::Number(aws_smithy_types::Number::NegInt(value)) => Ok(inventory_core::record::Value::Int(*value)),\n\
         \x20       aws_smithy_types::Document::Number(aws_smithy_types::Number::Float(value)) => Ok(inventory_core::record::Value::Float(inventory_core::record::Float::new(*value))),\n\
         \x20       aws_smithy_types::Document::Array(values) => {{\n\
         \x20           let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"document nesting depth overflow\"))?;\n\
         \x20           values.iter().map(|value| {function}(value, next_depth)).collect::<Result<Vec<_>, _>>().map(inventory_core::record::Value::List)\n\
         \x20       }}\n\
         \x20       aws_smithy_types::Document::Object(values) => {{\n\
         \x20           let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input(\"document nesting depth overflow\"))?;\n\
         \x20           values.iter().map(|(key, value)| {function}(value, next_depth).map(|value| (inventory_core::record::Key::Name(key.clone()), value))).collect::<Result<std::collections::BTreeMap<_, _>, _>>().map(inventory_core::record::Value::Map)\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n\n"
    )
}
