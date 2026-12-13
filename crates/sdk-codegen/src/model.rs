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

mod helpers;
use helpers::*;
pub(crate) use helpers::{invalid, io_error, read, read_json};
