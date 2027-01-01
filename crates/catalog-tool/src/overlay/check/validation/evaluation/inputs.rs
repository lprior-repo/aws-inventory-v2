mod binding_values;
mod branches;
mod destinations;
use super::{State, ViolationRule, paths};
use crate::overlay::check::validation::compatibility::compatible;
use crate::{
    overlay::{Binding, MemberPath, OperationName, OperationOverlay},
    plans::{self, Model, Vocabulary},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn gather_required_inputs(state: &mut State<'_, '_, '_>) {
    state.required = required_paths(state);
    state.required.sort();
    apply_fixed_inputs(state);
    apply_explicit_bindings(state);
    super::special_inputs::apply(state);
    state
        .derived_bindings
        .keys()
        .for_each(|path| paths::mark_provided(&mut state.provided, path.as_str()));
    apply_page_size(state);
    branches::apply(state);
    binding_values::producer_sets(state);
    destinations::validate(state);
}
fn required_paths(state: &mut State<'_, '_, '_>) -> Vec<String> {
    let supplied = state
        .item
        .fixed
        .keys()
        .chain(state.item.bind.keys())
        .map(|path| path.as_str().to_owned())
        .collect();
    match state.model.required_paths(state.name, &supplied) {
        Ok(paths) => paths,
        Err(reason) => {
            state.violations.push(paths::violation(
                state.service,
                state.name,
                "input",
                reason,
                ViolationRule::InvalidPath,
            ));
            Vec::new()
        }
    }
}

struct InputContext<'s, 'm> {
    service: &'s str,
    name: &'s str,
    model: &'s Model<'m>,
    overlays: &'s BTreeMap<String, OperationOverlay>,
    vocabulary: &'s Vocabulary,
    provided: &'s mut BTreeSet<String>,
    violations: &'s mut Vec<super::Violation>,
}

fn apply_fixed_inputs(state: &mut State<'_, '_, '_>) {
    let mut context = InputContext {
        service: state.service,
        name: state.name,
        model: state.model,
        overlays: state.overlays,
        vocabulary: state.vocabulary,
        provided: &mut state.provided,
        violations: &mut state.violations,
    };
    state
        .item
        .fixed
        .iter()
        .for_each(|(path, value)| check_fixed_input(&mut context, path, value));
}

fn check_fixed_input(
    context: &mut InputContext<'_, '_>,
    path: &MemberPath,
    value: &crate::overlay::FixedValue,
) {
    match context
        .model
        .resolve_member(context.name, "input", path.as_str())
    {
        Ok(Some((member, target)))
            if paths::fixed_matches(&target, member, value, context.model) =>
        {
            paths::mark_provided(context.provided, path.as_str());
        }
        Ok(_) => report_fixed(context, path.as_str(), ViolationRule::InvalidValue),
        Err(_reason) => report_fixed(context, path.as_str(), ViolationRule::InvalidPath),
    }
}

fn report_fixed(context: &mut InputContext<'_, '_>, value: &str, rule: ViolationRule) {
    push(
        context.service,
        context.name,
        context.violations,
        "fixed",
        value,
        rule,
    );
}

fn apply_explicit_bindings(state: &mut State<'_, '_, '_>) {
    let mut context = InputContext {
        service: state.service,
        name: state.name,
        model: state.model,
        overlays: state.overlays,
        vocabulary: state.vocabulary,
        provided: &mut state.provided,
        violations: &mut state.violations,
    };
    state
        .item
        .bind
        .iter()
        .for_each(|(path, binding)| validate_binding(&mut context, path, binding));
}

fn validate_binding(context: &mut InputContext<'_, '_>, path: &MemberPath, binding: &Binding) {
    let target = match context
        .model
        .resolve_member(context.name, "input", path.as_str())
    {
        Ok(Some((_, target))) => target,
        Ok(None) => {
            report_binding_path(context, path.as_str());
            return;
        }
        Err(_reason) => {
            report_binding_path(context, path.as_str());
            return;
        }
    };
    check_binding_target(context, path, binding, &target);
}

fn transformed_filter_list_valid(
    context: &InputContext<'_, '_>,
    filter_name: &str,
    target: &crate::plans::model::ShapeRef<'_>,
    binding: &Binding,
) -> bool {
    if filter_name.is_empty()
        || filter_name.len() > 256
        || filter_name.chars().any(char::is_control)
        || !source_binding_valid_for_string(context, binding)
    {
        return false;
    }
    let Some(list_member) = target.value.get("member") else {
        return false;
    };
    if crate::plans::model::shape_type(target.value) != Some("list") {
        return false;
    }
    let Some(list_shape_id) = crate::plans::model::target(list_member) else {
        return false;
    };
    let Some(list_shape) = context.model.shape(list_shape_id) else {
        return false;
    };
    if crate::plans::model::shape_type(list_shape.value) != Some("structure") {
        return false;
    }
    let Some(members) = list_shape
        .value
        .get("members")
        .and_then(serde_json::Value::as_object)
    else {
        return false;
    };
    member_is_string(context, members.get("Name"))
        && member_is_string_list(context, members.get("Values"))
}

fn member_is_string(context: &InputContext<'_, '_>, member: Option<&serde_json::Value>) -> bool {
    member
        .and_then(crate::plans::model::target)
        .and_then(|id| context.model.shape(id))
        .is_some_and(|shape| crate::plans::model::shape_type(shape.value) == Some("string"))
}

fn member_is_string_list(
    context: &InputContext<'_, '_>,
    member: Option<&serde_json::Value>,
) -> bool {
    let Some(shape_id) = member.and_then(crate::plans::model::target) else {
        return false;
    };
    let Some(shape) = context.model.shape(shape_id) else {
        return false;
    };
    if crate::plans::model::shape_type(shape.value) != Some("list") {
        return false;
    }
    let Some(value_member) = shape.value.get("member") else {
        return false;
    };
    value_member
        .get("target")
        .and_then(serde_json::Value::as_str)
        .and_then(|id| context.model.shape(id))
        .is_some_and(|item_shape| {
            crate::plans::model::shape_type(item_shape.value) == Some("string")
        })
}

fn source_binding_valid_for_string(context: &InputContext<'_, '_>, binding: &Binding) -> bool {
    let Some(string_shape) = context.model.shape("smithy.api#String") else {
        return false;
    };
    match binding {
        Binding::From { operation, path }
        | Binding::FromArn {
            operation, path, ..
        } => source_operation_binding_valid(context, operation, path, &string_shape),
        Binding::FromService { service, .. } => from_service_valid(service, &string_shape),
        Binding::Context {
            operation,
            source,
            path,
        } => context_binding_valid(context, operation, source, path, &string_shape),
        Binding::FromBranch { .. }
        | Binding::ContextFromBranch { .. }
        | Binding::FromUrl { .. }
        | Binding::FromAny(_)
        | Binding::Transformed { .. }
        | Binding::Account
        | Binding::AccountList
        | Binding::Region
        | Binding::RegionList => false,
    }
}
fn report_binding_path(context: &mut InputContext<'_, '_>, value: &str) {
    push(
        context.service,
        context.name,
        context.violations,
        "bind",
        value,
        ViolationRule::InvalidPath,
    );
}

fn check_binding_target(
    context: &mut InputContext<'_, '_>,
    path: &MemberPath,
    binding: &Binding,
    target: &crate::plans::model::ShapeRef<'_>,
) {
    if binding_valid(context, binding, target) {
        paths::mark_provided(context.provided, path.as_str());
    } else {
        push(
            context.service,
            context.name,
            context.violations,
            "bind",
            path.as_str(),
            ViolationRule::InvalidValue,
        );
    }
}

fn binding_valid(
    context: &InputContext<'_, '_>,
    binding: &Binding,
    target: &crate::plans::model::ShapeRef<'_>,
) -> bool {
    let inner_binding = match binding {
        Binding::Transformed {
            binding: inner_binding_2,
            transform: crate::overlay::BindingTransform::StripPrefix(prefix),
        } => {
            if !transformed_strip_prefix_valid(prefix, target, inner_binding_2) {
                return false;
            }
            inner_binding_2.as_ref()
        }
        Binding::Transformed {
            binding: inner_binding_2,
            transform: crate::overlay::BindingTransform::FilterList(filter_name),
        } => return transformed_filter_list_valid(context, filter_name, target, inner_binding_2),
        Binding::Context { .. }
        | Binding::FromBranch { .. }
        | Binding::ContextFromBranch { .. }
        | Binding::From { .. }
        | Binding::FromArn { .. }
        | Binding::FromUrl { .. }
        | Binding::FromService { .. }
        | Binding::FromAny(_)
        | Binding::Account
        | Binding::AccountList
        | Binding::Region
        | Binding::RegionList => binding,
    };
    match inner_binding {
        Binding::Account | Binding::Region => account_region_valid(target),
        Binding::AccountList | Binding::RegionList => {
            binding_values::text_list(context.model, target)
        }
        Binding::FromAny(alternatives) => {
            binding_values::alternatives(context, alternatives, target)
        }
        Binding::From { operation, path }
        | Binding::FromBranch {
            operation, path, ..
        }
        | Binding::FromArn {
            operation, path, ..
        }
        | Binding::FromUrl {
            operation, path, ..
        } => source_operation_binding_valid(context, operation, path, target),
        Binding::FromService { service, .. } => from_service_valid(service, target),
        Binding::Context {
            operation,
            source,
            path,
        }
        | Binding::ContextFromBranch {
            operation,
            source,
            path,
            ..
        } => context_binding_valid(context, operation, source, path, target),
        Binding::Transformed { .. } => false,
    }
}

fn transformed_strip_prefix_valid(
    prefix: &str,
    target: &crate::plans::model::ShapeRef<'_>,
    inner: &Binding,
) -> bool {
    if prefix.is_empty()
        || prefix.len() > 256
        || prefix.chars().any(char::is_control)
        || !matches!(
            plans::model::shape_type(target.value),
            Some("string" | "enum")
        )
    {
        return false;
    }
    matches!(
        inner,
        Binding::From { .. }
            | Binding::Context { .. }
            | Binding::FromArn { .. }
            | Binding::FromService { .. }
    )
}

fn account_region_valid(target: &crate::plans::model::ShapeRef<'_>) -> bool {
    plans::model::shape_type(target.value) == Some("string")
}

fn source_operation_binding_valid(
    context: &InputContext<'_, '_>,
    operation: &crate::overlay::OperationName,
    path: &crate::overlay::MemberPath,
    target: &crate::plans::model::ShapeRef<'_>,
) -> bool {
    source_binding_valid(
        context.model,
        context.overlays,
        context.vocabulary,
        (operation, path),
        target,
    )
}

fn from_service_valid(service: &str, target: &crate::plans::model::ShapeRef<'_>) -> bool {
    inventory_core::inventory::ServiceId::parse(service).is_ok()
        && matches!(
            plans::model::shape_type(target.value),
            Some("string" | "enum" | "byte" | "short" | "integer" | "long" | "boolean")
        )
}

fn context_binding_valid(
    context: &InputContext<'_, '_>,
    operation: &crate::overlay::OperationName,
    source: &crate::overlay::ContextSource,
    path: &crate::overlay::MemberPath,
    target: &crate::plans::model::ShapeRef<'_>,
) -> bool {
    match source {
        crate::overlay::ContextSource::SelectedItem => source_binding_valid(
            context.model,
            context.overlays,
            context.vocabulary,
            (operation, path),
            target,
        ),
        crate::overlay::ContextSource::Response | crate::overlay::ContextSource::Request => {
            let side = if *source == crate::overlay::ContextSource::Response {
                "output"
            } else {
                "input"
            };
            context
                .model
                .resolve_path(operation.as_str(), side, path.as_str())
                .ok()
                .flatten()
                .is_some_and(|item_source| compatible(context.model, &item_source, target))
        }
    }
}

fn source_binding_valid(
    model: &Model<'_>,
    overlays: &BTreeMap<String, OperationOverlay>,
    vocabulary: &Vocabulary,
    (parent, source_path): (&OperationName, &MemberPath),
    target: &crate::plans::model::ShapeRef<'_>,
) -> bool {
    paths::selected_for_parent(
        model,
        parent.as_str(),
        overlays.get(parent.as_str()),
        vocabulary,
    )
    .and_then(|selected| paths::resolve_selected(model, &selected, source_path.as_str()))
    .is_some_and(|source| compatible(model, &source, target))
}

fn push(
    service: &str,
    name: &str,
    violations: &mut Vec<super::Violation>,
    key: &str,
    value: &str,
    rule: ViolationRule,
) {
    violations.push(paths::violation(service, name, key, value, rule));
}

fn apply_page_size(state: &mut State<'_, '_, '_>) {
    let valid = paths::validate_page_size(
        state.service,
        state.name,
        &state.item,
        state.model,
        state.pagination.as_ref(),
        &mut state.violations,
    );
    if valid && page_size_provided(state) {
        mark_page_size(state);
    }
}

fn page_size_provided(state: &State<'_, '_, '_>) -> bool {
    state.item.page_size.is_some() || state.inferred_page_size.is_some()
}

fn mark_page_size(state: &mut State<'_, '_, '_>) {
    if let Some(plans::Pagination::Modeled {
        page_size: Some(path),
        ..
    }) = state.pagination.as_ref()
    {
        paths::mark_provided(&mut state.provided, path);
    }
}
#[cfg(test)]
mod filter_binding_tests {
    use super::*;
    use crate::overlay::{BindingTransform, ContextSource};
    use crate::plans::{Model, Vocabulary};
    use serde_json::{Value, json};

    fn filter_binding_valid(
        filter_shape: Value,
        filter_name: &str,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let value = json!({
            "smithy": "2.0",
            "shapes": {
                "n#Service": {"type": "service", "operations": [
                    {"target": "n#DescribeInstances"},
                    {"target": "n#DescribeTasks"}
                ]},
                "n#DescribeInstances": {"type": "operation", "output": {"target": "n#InstancesOutput"}},
                "n#InstancesOutput": {"type": "structure", "members": {
                    "InstanceId": {"target": "smithy.api#String"}
                }},
                "n#DescribeTasks": {"type": "operation", "input": {"target": "n#TasksInput"}},
                "n#TasksInput": {"type": "structure", "members": {
                    "Filters": {"target": "n#Filters"}
                }},
                "n#Filters": filter_shape,
                "n#Filter": {"type": "structure", "members": {
                    "Name": {"target": "smithy.api#String"},
                    "Values": {"target": "n#Strings"}
                }},
                "n#Strings": {"type": "list", "member": {"target": "smithy.api#String"}}
            }
        });
        let model = Model::parse(&value, "sample")?;
        let (_, target) = model
            .resolve_member("DescribeTasks", "input", "Filters")?
            .ok_or("Filters target absent")?;
        let overlays = BTreeMap::new();
        let vocabulary = Vocabulary::default();
        let mut provided = BTreeSet::new();
        let mut violations = Vec::new();
        let context = InputContext {
            service: "sample",
            name: "DescribeTasks",
            model: &model,
            overlays: &overlays,
            vocabulary: &vocabulary,
            provided: &mut provided,
            violations: &mut violations,
        };
        let binding = Binding::Transformed {
            binding: Box::new(Binding::Context {
                operation: crate::overlay::OperationName::new("DescribeInstances")?,
                source: ContextSource::Response,
                path: MemberPath::new("InstanceId")?,
            }),
            transform: BindingTransform::FilterList(filter_name.to_owned()),
        };
        Ok(binding_valid(&context, &binding, &target))
    }

    #[test]
    fn filter_binding_requires_list_of_named_string_filter()
    -> Result<(), Box<dyn std::error::Error>> {
        let correct = json!({"type": "list", "member": {"target": "n#Filter"}});
        assert!(filter_binding_valid(correct, "instance-id")?);
        let wrong = json!({"type": "list", "member": {"target": "smithy.api#String"}});
        assert!(!filter_binding_valid(wrong, "instance-id")?);
        assert!(!filter_binding_valid(
            json!({"type": "list", "member": {"target": "n#Filter"}}),
            "invalid\nname"
        )?);
        Ok(())
    }
}
