use super::{
    OperationOverlay, RuntimeCatalogCompileError, Service, Target, map_path_error, model_path,
    validate_binding_alternatives,
};
use crate::overlay::Binding;
use crate::overlay::MemberPath;

pub(super) fn validate(
    service: Service<'_>,
    input: Target,
    overlay: &OperationOverlay,
) -> Result<(), RuntimeCatalogCompileError> {
    overlay
        .bind
        .iter()
        .chain(
            overlay
                .branches
                .iter()
                .flat_map(|branch| branch.bind.iter()),
        )
        .try_for_each(|(path, binding)| {
            map_path_error(
                path.as_str(),
                validate_binding(&service, input, path, binding),
            )
        })
}

fn validate_binding(
    service: &Service<'_>,
    input: Target,
    path: &MemberPath,
    binding: &Binding,
) -> Result<(), RuntimeCatalogCompileError> {
    let target = model_path::resolve(*service, input, path.as_str())?.1;
    match binding {
        Binding::Region | Binding::Account => model_path::string_target(*service, target),
        Binding::AccountList | Binding::RegionList => {
            model_path::string_target(*service, model_path::list_element(*service, target)?)
        }
        Binding::FromAny(alternatives) => {
            validate_binding_alternatives(alternatives, path.as_str())
        }
        Binding::Transformed {
            binding: inner_binding,
            transform: crate::overlay::BindingTransform::StripPrefix(prefix),
        } => validate_transform(service, target, path, inner_binding, prefix),
        Binding::Transformed {
            binding: inner_binding,
            transform: crate::overlay::BindingTransform::FilterList(filter_name),
        } => {
            if !super::super::plans::bindings::valid_filter_transform(inner_binding, filter_name) {
                return Err(RuntimeCatalogCompileError::path(path.as_str()));
            }
            Ok(())
        }
        Binding::From { .. }
        | Binding::Context { .. }
        | Binding::FromArn { .. }
        | Binding::FromUrl { .. }
        | Binding::FromService { .. }
        | Binding::FromBranch { .. }
        | Binding::ContextFromBranch { .. } => Ok(()),
    }
}

fn validate_transform(
    service: &Service<'_>,
    target: Target,
    path: &MemberPath,
    binding: &Binding,
    prefix: &str,
) -> Result<(), RuntimeCatalogCompileError> {
    if !super::super::plans::bindings::valid_transform(binding, prefix) {
        return Err(RuntimeCatalogCompileError::path(path.as_str()));
    }
    model_path::string_target(*service, target)
}
