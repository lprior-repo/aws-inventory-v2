use crate::discovery::SdkInstall;
pub use crate::discovery::{discover, discover_all, discover_harness};
use crate::sdk_names::{module_ident, pascal_case};
use crate::sdk_source::SdkOperation;
use inventory_core::catalog::{Operation, Service, Target};
use inventory_core::record::{FieldId, MemberExclusions};
use serde_json::Value as JsonValue;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CodegenError {
    #[error("I/O failed at {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error(transparent)]
    Runtime(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("invalid harness scenario at {path}")]
    Toml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error(transparent)]
    SourceLayout(#[from] crate::source_layout::SourceLayoutError),
    #[error("unsupported modeled shape {name} ({kind})")]
    UnsupportedShape { name: String, kind: String },
    #[error("pinned model for {service} is missing at {path}")]
    MissingModel { service: String, path: PathBuf },
    #[error("SDK crate {package} for {service} is not installed")]
    MissingSdkCrate { service: String, package: String },
    #[error("SDK operation {service}/{operation} is not available in {sdk_source}")]
    MissingOperation {
        service: String,
        operation: String,
        sdk_source: String,
    },
    #[error("invalid model metadata for {service}: {detail}")]
    InvalidModel { service: String, detail: String },
    #[error(transparent)]
    Record(#[from] inventory_core::record::RecordError),
    #[error(transparent)]
    Build(#[from] inventory_core::record::BuildError),
}

pub type ModelError = CodegenError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceModel {
    pub catalog_name: String,
    pub sdk_package: String,
    pub sdk_crate: String,
    pub sdk_version: Option<String>,
    pub sdk_module: String,
    pub model_path: PathBuf,
    pub operations: Vec<OperationModel>,
    pub shapes: Vec<ShapeModel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationModel {
    pub service: String,
    pub operation: String,
    pub aliases: Vec<String>,
    pub excluded_fields: Vec<u32>,
    pub deprecated: bool,
    pub sdk_crate: String,
    pub sdk_module: String,
    pub method: String,
    pub input: InputShape,
    pub output: OutputShape,
    pub snapshot_source_fields: Vec<String>,
    pub snapshot_wire_fields: Vec<String>,
    pub completion_flag_field: Option<String>,
    pub completion_wire_field: Option<String>,
    pub wire_protocol: Option<String>,
}

#[derive(Clone)]
pub(crate) struct OperationSelection<'a> {
    pub(crate) operation: Operation<'a>,
    pub(crate) excluded_members: Option<MemberExclusions>,
    pub(crate) snapshot_source_ids: Vec<u32>,
    pub(crate) completion_flag_id: Option<u32>,
    pub(crate) wire_protocol: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputShape {
    pub operation: String,
    pub method: String,
    pub sdk_type: String,
    pub fields: Vec<FieldModel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputShape {
    pub operation: String,
    pub method: String,
    pub sdk_type: String,
    pub deprecated: bool,
    pub fields: Vec<FieldModel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldModel {
    pub id: u32,
    pub name: String,
    /// Protocol-specific Smithy member names used by response-presence scanning.
    pub json_name: Option<String>,
    pub xml_name: Option<String>,
    pub http_payload: bool,
    pub sdk_name: Option<String>,
    pub sdk_field_name: String,
    pub sdk_field_optional: bool,
    pub sdk_storage_type: String,
    pub sdk_variant_name: Option<String>,
    pub sdk_variant_payload_type: Option<String>,
    pub shape: ShapeRef,
    pub required: bool,
    pub deprecated: bool,
    pub setter_deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeModel {
    pub name: String,
    pub kind: String,
    pub sdk_type: String,
    pub members: Vec<FieldModel>,
    pub member: Option<ShapeRef>,
    pub key: Option<ShapeRef>,
    pub value: Option<ShapeRef>,
    pub streaming: bool,
    pub enum_values: Vec<String>,
    pub build_fallible: bool,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeRef {
    pub name: String,
    pub kind: String,
    pub sdk_type: String,
    pub streaming: bool,
}
struct OperationBuildContext<'service, 'data> {
    service: Service<'service>,
    namespace: &'data str,
    model_shapes: &'data serde_json::Map<String, JsonValue>,
    shapes: &'data [ShapeModel],
    sdk: &'data SdkInstall,
    source_operations: &'data std::collections::BTreeMap<String, SdkOperation>,
    source_layout: &'data crate::source_layout::SdkSourceLayout,
}

pub(crate) fn build_model(
    service: Service<'_>,
    selections: &[OperationSelection<'_>],
    sdk: &SdkInstall,
    model: &JsonValue,
    model_path: &Path,
    source_operations: &std::collections::BTreeMap<String, SdkOperation>,
) -> Result<ServiceModel, CodegenError> {
    let name = service.name()?.to_owned();
    let model_shapes = object(model, "shapes", &name)?;
    let namespace = service
        .shape_id()?
        .split_once('#')
        .map(|(prefix, _)| prefix)
        .ok_or_else(|| invalid(&name, "service shape ID has no namespace"))?;
    let mut shapes = reachable_shapes(
        service,
        selections,
        namespace,
        model_shapes,
        &sdk.crate_name,
    )?;
    let selected_operations = selections
        .iter()
        .map(|selection| {
            let operation = selection.operation.name()?;
            source_operations
                .get(operation)
                .cloned()
                .ok_or_else(|| missing_operation(&name, operation, sdk))
        })
        .collect::<Result<Vec<_>, CodegenError>>()?;
    let roots = selections
        .iter()
        .zip(&selected_operations)
        .map(|(selection, operation)| -> Result<_, CodegenError> {
            Ok(crate::source_layout::OperationRoots {
                operation,
                input_shape: operation_root_name(service, selection.operation.input()?, &name)?,
                output_shape: operation_root_name(service, selection.operation.output()?, &name)?,
            })
        })
        .collect::<Result<Vec<_>, CodegenError>>()?;
    let source_layout = crate::source_layout::inspect(&sdk.path, &roots, &shapes)?;
    shapes = apply_shape_layouts(shapes, &source_layout, namespace, model_shapes)?;
    shapes = with_prelude_shapes(shapes, &sdk.crate_name)?;
    let operation_context = OperationBuildContext {
        service,
        namespace,
        model_shapes,
        shapes: &shapes,
        sdk,
        source_operations,
        source_layout: &source_layout,
    };
    let mut operations = selections
        .iter()
        .map(|selection| build_operation(selection, &operation_context))
        .collect::<Result<Vec<_>, _>>()?;
    operations.sort_by(|left, right| left.operation.cmp(&right.operation));
    Ok(ServiceModel {
        catalog_name: name,
        sdk_package: sdk.package.clone(),
        sdk_crate: sdk.crate_name.clone(),
        sdk_version: Some(sdk.version.clone()),
        sdk_module: module_ident(service.name()?),
        model_path: model_path.to_owned(),
        operations,
        shapes,
    })
}

fn build_operation(
    selection: &OperationSelection<'_>,
    context: &OperationBuildContext<'_, '_>,
) -> Result<OperationModel, CodegenError> {
    let operation = selection.operation;
    let service_name = context.service.name()?.to_owned();
    let operation_name = operation.name()?.to_owned();
    let source = context
        .source_operations
        .get(&operation_name)
        .ok_or_else(|| missing_operation(&service_name, &operation_name, context.sdk))?;
    let layout = context
        .source_layout
        .operations
        .get(&source.module)
        .ok_or_else(|| invalid(&service_name, "SDK operation storage layout is missing"))?;
    let (mut input_fields, mut output_fields) = operation_fields(
        context.service,
        operation,
        context.namespace,
        context.model_shapes,
        context.shapes,
        &service_name,
    )?;
    apply_field_layouts(
        &mut input_fields,
        &layout.input,
        &context.source_layout.shapes,
        &service_name,
    )?;
    apply_field_layouts(
        &mut output_fields,
        &layout.output,
        &context.source_layout.shapes,
        &service_name,
    )?;
    let owner = format!("{service_name}/{operation_name}");
    let (
        snapshot_source_fields,
        snapshot_wire_fields,
        completion_flag_field,
        completion_wire_field,
    ) = wire_presence_fields(&output_fields, selection, &owner)?;
    Ok(OperationModel {
        service: service_name.clone(),
        operation: operation_name.clone(),
        aliases: Vec::new(),
        excluded_fields: excluded_fields(selection, context.shapes)?,
        deprecated: source.deprecated,
        sdk_crate: context.sdk.crate_name.clone(),
        sdk_module: module_ident(&service_name),
        method: source.method.clone(),
        input: InputShape {
            operation: operation_name.clone(),
            method: source.method.clone(),
            sdk_type: operation_type(context.sdk, source, &source.input_type),
            fields: input_fields,
        },
        output: OutputShape {
            operation: operation_name,
            method: source.method.clone(),
            sdk_type: operation_type(context.sdk, source, &source.output_type),
            deprecated: layout.output_deprecated,
            fields: output_fields,
        },
        snapshot_source_fields,
        snapshot_wire_fields,
        completion_flag_field,
        completion_wire_field,
        wire_protocol: selection.wire_protocol.map(str::to_owned),
    })
}

type WirePresenceFields = (Vec<String>, Vec<String>, Option<String>, Option<String>);

fn wire_presence_fields(
    fields: &[FieldModel],
    selection: &OperationSelection<'_>,
    service: &str,
) -> Result<WirePresenceFields, CodegenError> {
    // Presence scanning is intentionally limited to members on the operation output root.
    fn wire_name<'a>(field: &'a FieldModel, protocol: Option<&str>) -> &'a str {
        match protocol {
            Some("Json") => field.json_name.as_deref().unwrap_or(&field.name),
            Some("Xml") | Some("QueryXml") => field.xml_name.as_deref().unwrap_or(&field.name),
            _ => &field.name,
        }
    }
    if selection
        .snapshot_source_ids
        .iter()
        .chain(selection.completion_flag_id.iter())
        .any(|id| {
            fields
                .iter()
                .find(|field| field.id == *id)
                .is_some_and(|field| field.http_payload && !field.sdk_field_optional)
        })
    {
        return Err(invalid(
            service,
            "httpPayload output member must use optional SDK storage to preserve wire presence",
        ));
    }
    let snapshot_fields = selection
        .snapshot_source_ids
        .iter()
        .filter_map(|id| fields.iter().find(|field| field.id == *id))
        // httpPayload owns the complete response document. SDK output Option storage
        // already distinguishes absent from empty for these members, so they must not
        // be looked up as document-root properties.
        .filter(|field| !field.http_payload)
        .collect::<Vec<_>>();
    let snapshot = snapshot_fields
        .iter()
        .map(|field| wire_name(field, selection.wire_protocol).to_owned())
        .collect();
    let snapshot_source = snapshot_fields
        .iter()
        .map(|field| field.name.clone())
        .collect();
    let completion_field = selection
        .completion_flag_id
        .map(|id| root_field_name(fields, id, service))
        .transpose()?
        .filter(|name| {
            fields
                .iter()
                .find(|field| &field.name == name)
                .is_some_and(|field| !field.http_payload)
        });
    let completion_wire = completion_field
        .as_ref()
        .and_then(|name| fields.iter().find(|field| &field.name == name))
        .map(|field| wire_name(field, selection.wire_protocol).to_owned());
    Ok((snapshot_source, snapshot, completion_field, completion_wire))
}

fn root_field_name(fields: &[FieldModel], id: u32, service: &str) -> Result<String, CodegenError> {
    fields
        .iter()
        .find(|field| field.id == id)
        .map(|field| field.name.clone())
        .ok_or_else(|| {
            invalid(
                service,
                &format!("catalog wire-presence member {id} is missing from output"),
            )
        })
}
fn apply_shape_layouts(
    mut shapes: Vec<ShapeModel>,
    source: &crate::source_layout::SdkSourceLayout,
    namespace: &str,
    model_shapes: &serde_json::Map<String, JsonValue>,
) -> Result<Vec<ShapeModel>, CodegenError> {
    shapes.iter_mut().try_for_each(|shape| {
        shape.deprecated = false;
        if let Some(layout) = source.shapes.get(&shape.name) {
            shape.sdk_type = layout.sdk_type.clone();
            shape.kind = layout.kind.clone();
            shape.build_fallible = layout.build_fallible;
            shape.deprecated = layout.deprecated;
            apply_field_layouts(
                &mut shape.members,
                &layout.members,
                &source.shapes,
                &shape.name,
            )?;
        } else if matches!(shape.kind.as_str(), "structure" | "union")
            || !shape.enum_values.is_empty()
        {
            return Err(invalid(
                &shape.name,
                "SDK source layout is missing modeled shape",
            ));
        }
        shape
            .member
            .iter_mut()
            .chain(shape.key.iter_mut())
            .chain(shape.value.iter_mut())
            .try_for_each(|reference| resolve_shape_ref(reference, &source.shapes, &shape.name))
    })?;
    resolve_model_shape_types(&mut shapes, namespace, model_shapes)?;
    for shape in &mut shapes {
        if matches!(shape.kind.as_str(), "list" | "map") {
            shape.deprecated |= shape
                .member
                .iter()
                .chain(shape.key.iter())
                .chain(shape.value.iter())
                .any(|reference| {
                    source
                        .shapes
                        .get(&reference.name)
                        .is_some_and(|layout| layout.deprecated)
                });
        }
    }
    Ok(shapes)
}

fn apply_field_layouts(
    fields: &mut [FieldModel],
    layouts: &[crate::source_layout::FieldStorageLayout],
    shapes: &std::collections::BTreeMap<String, crate::source_layout::ShapeStorageLayout>,
    owner: &str,
) -> Result<(), CodegenError> {
    fields.iter_mut().try_for_each(|field| {
        let matching = layouts
            .iter()
            .filter(|layout| layout.smithy_name == field.name)
            .collect::<Vec<_>>();
        let layout = match matching.as_slice() {
            [layout] => *layout,
            [] => {
                return Err(invalid(
                    owner,
                    &format!("SDK field layout missing {}", field.name),
                ));
            }
            _ => {
                return Err(invalid(
                    owner,
                    &format!("SDK field layout is ambiguous for {}", field.name),
                ));
            }
        };
        field.deprecated = layout.deprecated;
        field.setter_deprecated = layout.setter_deprecated;
        field.sdk_name = layout.sdk_name.clone();
        field.sdk_field_name = layout.field_name.clone();
        field.sdk_field_optional = layout.is_optional;
        field.sdk_storage_type = layout.storage_type.clone();
        field.sdk_variant_name = layout.union_variant.clone();
        field.sdk_variant_payload_type = layout.union_payload_type.clone();
        resolve_shape_ref(&mut field.shape, shapes, owner)
    })
}

fn resolve_shape_ref(
    reference: &mut ShapeRef,
    shapes: &std::collections::BTreeMap<String, crate::source_layout::ShapeStorageLayout>,
    owner: &str,
) -> Result<(), CodegenError> {
    if let Some(layout) = shapes.get(&reference.name) {
        reference.sdk_type = layout.sdk_type.clone();
        reference.kind = layout.kind.clone();
    } else if matches!(reference.kind.as_str(), "structure" | "union") {
        return Err(invalid(
            owner,
            &format!(
                "SDK source layout is missing referenced shape {}",
                reference.name
            ),
        ));
    }
    Ok(())
}
fn resolve_model_shape_types(
    shapes: &mut [ShapeModel],
    namespace: &str,
    model_shapes: &serde_json::Map<String, JsonValue>,
) -> Result<(), CodegenError> {
    let resolved = shapes.iter().try_fold(
        std::collections::BTreeMap::new(),
        |mut types, shape| -> Result<_, CodegenError> {
            types.insert(
                shape.name.clone(),
                resolve_model_shape_type(
                    &shape.name,
                    shapes,
                    &mut std::collections::BTreeSet::new(),
                    namespace,
                    model_shapes,
                )?,
            );
            Ok(types)
        },
    )?;
    shapes.iter_mut().try_for_each(|shape| {
        shape.sdk_type = resolved
            .get(&shape.name)
            .cloned()
            .ok_or_else(|| invalid(&shape.name, "resolved SDK type is missing"))?;
        shape.members.iter_mut().try_for_each(|field| {
            resolve_type_reference(&mut field.shape, &resolved, &shape.name)
        })?;
        shape
            .member
            .iter_mut()
            .chain(shape.key.iter_mut())
            .chain(shape.value.iter_mut())
            .try_for_each(|reference| resolve_type_reference(reference, &resolved, &shape.name))
    })
}

fn resolve_model_shape_type(
    name: &str,
    shapes: &[ShapeModel],
    collections: &mut std::collections::BTreeSet<String>,
    namespace: &str,
    model_shapes: &serde_json::Map<String, JsonValue>,
) -> Result<String, CodegenError> {
    let shape = shapes
        .iter()
        .find(|shape| shape.name == name)
        .ok_or_else(|| invalid(name, "reachable SDK shape is missing"))?;
    match shape.kind.as_str() {
        "list" => {
            if !collections.insert(name.to_owned()) {
                return Err(invalid(name, "direct recursive collection type"));
            }
            let member = shape
                .member
                .as_ref()
                .ok_or_else(|| invalid(name, "list member shape is missing"))?;
            let model_shape = model_shape_for_target(name, namespace, model_shapes)?;
            let member_type = resolve_model_shape_type(
                &member.name,
                shapes,
                collections,
                namespace,
                model_shapes,
            )?;
            let member_type = if is_sparse(model_shape) {
                format!("Option<{member_type}>")
            } else {
                member_type
            };
            let rendered = format!("Vec<{member_type}>");
            collections.remove(name);
            Ok(rendered)
        }
        "map" => {
            if !collections.insert(name.to_owned()) {
                return Err(invalid(name, "direct recursive collection type"));
            }
            let key = shape
                .key
                .as_ref()
                .ok_or_else(|| invalid(name, "map key shape is missing"))?;
            let value = shape
                .value
                .as_ref()
                .ok_or_else(|| invalid(name, "map value shape is missing"))?;
            let model_shape = model_shape_for_target(name, namespace, model_shapes)?;
            let key_type =
                resolve_model_shape_type(&key.name, shapes, collections, namespace, model_shapes)?;
            let value_type = resolve_model_shape_type(
                &value.name,
                shapes,
                collections,
                namespace,
                model_shapes,
            )?;
            let value_type = if is_sparse(model_shape) {
                format!("Option<{value_type}>")
            } else {
                value_type
            };
            let rendered = format!("std::collections::HashMap<{key_type}, {value_type}>");
            collections.remove(name);
            Ok(rendered)
        }
        _ => Ok(shape.sdk_type.clone()),
    }
}

fn resolve_type_reference(
    reference: &mut ShapeRef,
    resolved: &std::collections::BTreeMap<String, String>,
    owner: &str,
) -> Result<(), CodegenError> {
    if let Some(sdk_type) = resolved.get(&reference.name) {
        reference.sdk_type = sdk_type.clone();
        return Ok(());
    }
    if prelude_kind(&reference.name).is_some() {
        return Ok(());
    }
    Err(invalid(
        owner,
        &format!("SDK type for {} is missing", reference.name),
    ))
}

fn operation_fields(
    service: Service<'_>,
    operation: Operation<'_>,
    namespace: &str,
    model_shapes: &serde_json::Map<String, JsonValue>,
    shapes: &[ShapeModel],
    service_name: &str,
) -> Result<(Vec<FieldModel>, Vec<FieldModel>), CodegenError> {
    let input_target = operation.input()?;
    let output_target = operation.output()?;
    let input_fields = operation_root(service, input_target, shapes, service_name)?;
    let output_fields = operation_root(service, output_target, shapes, service_name)?;
    let smithy_id = format!("{namespace}#{}", operation.name()?);
    let model_operation = model_shapes.get(&smithy_id).ok_or_else(|| {
        invalid(
            service_name,
            &format!("missing Smithy operation {smithy_id}"),
        )
    })?;
    verify_operation_shapes(
        service,
        model_operation,
        input_target,
        output_target,
        service_name,
    )?;
    Ok((input_fields, output_fields))
}

fn excluded_fields(
    selection: &OperationSelection<'_>,
    shapes: &[ShapeModel],
) -> Result<Vec<u32>, CodegenError> {
    let excluded_members = selection.excluded_members;
    shapes
        .iter()
        .flat_map(|shape| shape.members.iter())
        .try_fold(
            std::collections::BTreeSet::new(),
            |mut excluded, member| -> Result<_, CodegenError> {
                let field_id = FieldId::new(member.id)?;
                if excluded_members.is_some_and(|members| members.contains(field_id)) {
                    excluded.insert(member.id);
                }
                Ok(excluded)
            },
        )
        .map(|ids| ids.into_iter().collect())
}

fn missing_operation(service: &str, operation: &str, sdk: &SdkInstall) -> CodegenError {
    CodegenError::MissingOperation {
        service: service.to_owned(),
        operation: operation.to_owned(),
        sdk_source: sdk.path.join("src/client").display().to_string(),
    }
}

/// Name of the Smithy shape bound as an operation input or output; the prelude unit is `Unit`.
fn operation_root_name(
    service: Service<'_>,
    target: Target,
    service_name: &str,
) -> Result<String, CodegenError> {
    match target {
        Target::Shape(index) => {
            let shape = service
                .shape(index)?
                .ok_or_else(|| invalid(service_name, "operation shape target is out of range"))?;
            Ok(shape.name()?.to_owned())
        }
        Target::Prelude("unit" | "Unit") => Ok("Unit".to_owned()),
        _ => Err(CodegenError::UnsupportedShape {
            name: format!("{target:?}"),
            kind: "operation input/output prelude shape".to_owned(),
        }),
    }
}

/// Smithy members of an operation input or output; the prelude unit has none.
fn operation_root(
    service: Service<'_>,
    target: Target,
    shapes: &[ShapeModel],
    service_name: &str,
) -> Result<Vec<FieldModel>, CodegenError> {
    let name = operation_root_name(service, target, service_name)?;
    if matches!(target, Target::Prelude(_)) {
        return Ok(Vec::new());
    }
    shapes
        .iter()
        .find(|shape| shape.name == name)
        .map(|shape| shape.members.clone())
        .ok_or_else(|| invalid(service_name, &format!("unreachable operation root {name}")))
}

fn verify_operation_shapes(
    service: Service<'_>,
    operation: &JsonValue,
    input: Target,
    output: Target,
    service_name: &str,
) -> Result<(), CodegenError> {
    [("input", input), ("output", output)]
        .into_iter()
        .try_for_each(|(key, target)| {
            let model_name = operation
                .get(key)
                .and_then(|value| value.get("target"))
                .and_then(JsonValue::as_str)
                .and_then(|target| target.rsplit('#').next());
            let catalog_name = match target {
                Target::Shape(index) => service
                    .shape(index)?
                    .ok_or_else(|| invalid(service_name, "operation root target is out of range"))?
                    .name()?,
                Target::Prelude("unit" | "Unit") => "Unit",
                _ => {
                    return Err(CodegenError::UnsupportedShape {
                        name: format!("{target:?}"),
                        kind: "operation target".to_owned(),
                    });
                }
            };
            if model_name == Some(catalog_name) {
                Ok(())
            } else {
                Err(invalid(
                    service_name,
                    &format!("Smithy {key} target differs from catalog"),
                ))
            }
        })
}

fn operation_type(sdk: &SdkInstall, operation: &SdkOperation, shape: &str) -> String {
    format!(
        "{}::operation::{}::{shape}",
        sdk.crate_name, operation.module
    )
}

fn reachable_shapes(
    service: Service<'_>,
    selections: &[OperationSelection<'_>],
    namespace: &str,
    model_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<Vec<ShapeModel>, CodegenError> {
    let (mut pending, mut preludes) = selections.iter().try_fold(
        (Vec::new(), std::collections::BTreeSet::new()),
        |(mut indexes, mut prelude_names), selection| -> Result<_, CodegenError> {
            [selection.operation.input()?, selection.operation.output()?]
                .into_iter()
                .for_each(|target| match target {
                    Target::Shape(index) => indexes.push(index),
                    Target::Prelude(name) if !matches!(name, "Unit" | "unit") => {
                        prelude_names.insert(name.to_owned());
                    }
                    _ => {}
                });
            Ok((indexes, prelude_names))
        },
    )?;
    let mut visited = std::collections::BTreeSet::new();
    while let Some(index) = pending.pop() {
        if !visited.insert(index) {
            continue;
        }
        let shape = service
            .shape(index)?
            .ok_or_else(|| invalid("catalog", "reachable shape index is out of range"))?;
        shape
            .members()?
            .try_for_each(|member| -> Result<(), CodegenError> {
                match member?.target {
                    Target::Shape(target) => pending.push(target),
                    Target::Prelude(name) => {
                        preludes.insert(name.to_owned());
                    }
                    _ => {}
                }
                Ok(())
            })?;
        [shape.element()?, shape.map_key()?, shape.map_value()?]
            .into_iter()
            .flatten()
            .for_each(|target| match target {
                Target::Shape(target) => pending.push(target),
                Target::Prelude(name) => {
                    preludes.insert(name.to_owned());
                }
                _ => {}
            });
    }
    let modeled = visited
        .into_iter()
        .map(|index| {
            let shape = service
                .shape(index)?
                .ok_or_else(|| invalid("catalog", "reachable shape index is out of range"))?;
            build_shape(service, shape, namespace, model_shapes, sdk_crate)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let prelude = preludes
        .into_iter()
        .map(|name| prelude_shape_model(&name, sdk_crate))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(modeled.into_iter().chain(prelude).collect())
}

fn build_shape(
    service: Service<'_>,
    shape: inventory_core::catalog::Shape<'_>,
    namespace: &str,
    all_shapes: &serde_json::Map<String, JsonValue>,
    sdk_crate: &str,
) -> Result<ShapeModel, CodegenError> {
    let service_name = service.name()?.to_owned();
    let name = shape.name()?.to_owned();
    let modeled_kind = scalar_kind(shape.kind()?);
    let id = format!("{namespace}#{name}");
    let model_shape = all_shapes.get(&id).ok_or_else(|| {
        invalid(
            &service_name,
            &format!("catalog shape {id} absent from pinned model"),
        )
    })?;
    let enum_values = enum_values(model_shape);
    let kind = if modeled_kind == "string" && !enum_values.is_empty() {
        "enum".to_owned()
    } else {
        modeled_kind
    };
    let members = shape
        .members()?
        .map(|item| {
            build_field(
                service,
                item?,
                &name,
                model_shape,
                namespace,
                all_shapes,
                sdk_crate,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let member = collection_ref(shape.element()?, service, namespace, all_shapes, sdk_crate)?;
    let key = collection_ref(shape.map_key()?, service, namespace, all_shapes, sdk_crate)?;
    let value = collection_ref(
        shape.map_value()?,
        service,
        namespace,
        all_shapes,
        sdk_crate,
    )?;
    let sdk_type =
        match collection_type(&name, &kind, member.as_ref(), key.as_ref(), value.as_ref()) {
            Some(result) => result?,
            None => shape_type(&name, &kind, model_shape, namespace, all_shapes, sdk_crate)?,
        };
    Ok(ShapeModel {
        name,
        kind,
        sdk_type,
        members,
        member,
        key,
        value,
        streaming: is_streaming(model_shape),
        enum_values,
        build_fallible: false,
        deprecated: false,
    })
}

fn collection_type(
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

fn build_field(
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

fn shape_reference(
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
fn with_prelude_shapes(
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

fn prelude_shape_model(name: &str, sdk_crate: &str) -> Result<ShapeModel, CodegenError> {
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

fn prelude_shape_ref(name: &str, sdk_crate: &str) -> Result<ShapeRef, CodegenError> {
    let (kind, sdk_type) = prelude_type(name, sdk_crate)?;
    Ok(ShapeRef {
        name: name.to_owned(),
        kind: kind.to_owned(),
        sdk_type,
        streaming: false,
    })
}

fn prelude_kind(name: &str) -> Option<&'static str> {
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

fn prelude_type(name: &str, sdk_crate: &str) -> Result<(&'static str, String), CodegenError> {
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

fn collection_ref(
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

fn is_streaming(model: &JsonValue) -> bool {
    model
        .get("traits")
        .and_then(|traits| traits.get("smithy.api#streaming"))
        .is_some()
}
fn is_sparse(model: &JsonValue) -> bool {
    model
        .get("traits")
        .and_then(|traits| traits.get("smithy.api#sparse"))
        .is_some()
}

fn shape_type(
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

fn shape_type_inner(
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

fn target_sdk_type(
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

fn model_shape_for_target<'a>(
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
fn scalar_kind(kind: &str) -> String {
    match kind {
        "intEnum" => "integer".to_owned(),
        other => other.to_owned(),
    }
}

/// SDK variant identities, one per Smithy enum value. An `enum` shape is keyed by member name. An
/// enum trait entry (`{"value": "LOW", "name": "LowLatency"}`) is keyed by its `name`, the wire
/// `value` only when no `name` is given.
fn enum_values(shape: &JsonValue) -> Vec<String> {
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

fn object<'a>(
    value: &'a JsonValue,
    field: &str,
    owner: &str,
) -> Result<&'a serde_json::Map<String, JsonValue>, CodegenError> {
    value
        .get(field)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| invalid(owner, &format!("missing object {field}")))
}

fn text<'a>(value: &'a JsonValue, field: &str, owner: &str) -> Result<&'a str, CodegenError> {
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
