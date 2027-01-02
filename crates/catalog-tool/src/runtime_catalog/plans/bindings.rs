use super::{
    Binding, OperationOverlay, RuntimeCatalogCompileError, Value, binding_alternatives,
    catalog_service, encode, fixed_input, routing, selected_path, selection,
};
use crate::overlay::{BindingTransform, ContextSource, MemberPath, OperationName};

mod sources;

pub(super) fn binding_values(
    service: &str,
    operation: inventory_core::catalog::Operation<'_>,
    overlay: &OperationOverlay,
    services: &super::super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let bindings = overlay
        .bind
        .iter()
        .map(|(path, binding)| binding_value(service, path, binding, services))
        .chain(overlay.fixed.iter().map(|(path, value)| {
            let model = catalog_service(services, service)?;
            let target =
                super::super::model_path::resolve(model, operation.input()?, path.as_str())?.1;
            let resolved_value = fixed_input::compile(&model, target, value, path.as_str())?;
            binding_record(
                path,
                2,
                (resolved_value, Value::Null, Value::Null),
                services,
            )
        }))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::List(bindings))
}

pub(super) fn binding_value(
    service: &str,
    path: &MemberPath,
    binding: &Binding,
    services: &super::super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    if let Binding::Transformed {
        binding: inner_binding,
        transform: BindingTransform::StripPrefix(prefix),
    } = binding
    {
        if !valid_transform(inner_binding, prefix) {
            return Err(path_error(path));
        }
        return encode::map([
            (1, encode::path(services, path.as_str())?),
            (2, Value::Int(9)),
            (3, sources::encode(service, path, inner_binding, services)?),
            (4, Value::Text(prefix.clone())),
        ]);
    }
    if let Binding::Transformed {
        binding: inner_binding,
        transform: BindingTransform::FilterList(filter_name),
    } = binding
    {
        if !valid_filter_transform(inner_binding, filter_name) {
            return Err(path_error(path));
        }
        return encode::map([
            (1, encode::path(services, path.as_str())?),
            (2, Value::Int(15)),
            (3, sources::encode(service, path, inner_binding, services)?),
            (4, Value::Text(filter_name.clone())),
            (5, Value::Int(i64::from(services.field_id("Name")?.value()))),
            (
                6,
                Value::Int(i64::from(services.field_id("Values")?.value())),
            ),
        ]);
    }
    sources::encode(service, path, binding, services)
}

pub(in crate::runtime_catalog) fn valid_filter_transform(
    binding: &Binding,
    filter_name: &str,
) -> bool {
    !filter_name.is_empty()
        && filter_name.len() <= 256
        && !filter_name.chars().any(char::is_control)
        && matches!(
            binding,
            Binding::From { .. }
                | Binding::Context { .. }
                | Binding::FromArn { .. }
                | Binding::FromService { .. }
        )
}

pub(in crate::runtime_catalog) fn valid_transform(binding: &Binding, prefix: &str) -> bool {
    !prefix.is_empty()
        && prefix.len() <= 256
        && !prefix.chars().any(char::is_control)
        && matches!(
            binding,
            Binding::From { .. }
                | Binding::Context { .. }
                | Binding::FromArn { .. }
                | Binding::FromService { .. }
        )
}

fn nulls() -> (Value, Value, Value) {
    (Value::Null, Value::Null, Value::Null)
}
fn path_error(path: &MemberPath) -> RuntimeCatalogCompileError {
    RuntimeCatalogCompileError::path(path.as_str())
}

struct OperationRef<'a> {
    service: &'a str,
    operation: &'a OperationName,
}

struct BranchRef<'a> {
    branch: &'a str,
    source: ContextSource,
}

fn operation_binding(
    identity: OperationRef<'_>,
    target: &MemberPath,
    source: &MemberPath,
    tag: i64,
    services: &super::super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let OperationRef { service, operation } = identity;
    binding_record(
        target,
        tag,
        (
            Value::Text(service.to_owned()),
            Value::Text(operation.to_string()),
            selected_path(services, source.as_str())?,
        ),
        services,
    )
}

pub(super) fn binding_record(
    path: &MemberPath,
    source: i64,
    values: (Value, Value, Value),
    services: &super::super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let (third, fourth, fifth) = values;
    let present = [(3, third), (4, fourth), (5, fifth)]
        .into_iter()
        .filter(|(_, value)| !matches!(value, Value::Null));
    encode::map(
        [
            (1, encode::path(services, path.as_str())?),
            (2, Value::Int(source)),
        ]
        .into_iter()
        .chain(present),
    )
}

fn branch_binding(
    identity: OperationRef<'_>,
    target: &MemberPath,
    branch_source: BranchRef<'_>,
    path: &MemberPath,
    services: &super::super::ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let OperationRef { service, operation } = identity;
    let BranchRef { branch, source } = branch_source;
    if !routing::valid_branch_name(branch) {
        return Err(path_error(target));
    }
    encode::map([
        (1, encode::path(services, target.as_str())?),
        (2, Value::Int(13)),
        (3, Value::Text(service.to_owned())),
        (4, Value::Text(operation.to_string())),
        (5, selected_path(services, path.as_str())?),
        (6, Value::Text(branch.to_owned())),
        (7, Value::Int(selection::source_tag(source))),
    ])
}
