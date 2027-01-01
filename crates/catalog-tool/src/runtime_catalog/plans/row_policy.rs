use super::{encode, selected_path};
use crate::{
    overlay::{ContextSource, MissingSelected, RowOperand, RowPolicy, RowPredicate, RowValueType},
    runtime_catalog::{RuntimeCatalogCompileError, ServiceIndex},
};
use inventory_core::{
    catalog::{Operation, Service, Target},
    record::Value,
};

pub(super) struct RowPolicyCompileCtx<'p, 'a> {
    pub(super) service: &'p Service<'a>,
    pub(super) operation: &'p Operation<'a>,
    pub(super) items: Option<&'p crate::overlay::ItemSelector>,
    pub(super) checked: &'p crate::overlay::CheckedOverlays,
    pub(super) services: &'p ServiceIndex<'a>,
}

pub(super) fn compile(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    policy: &RowPolicy,
    service_name: &str,
) -> Result<Option<(u32, Value)>, RuntimeCatalogCompileError> {
    validate_assertion_count(policy)?;
    if is_empty_policy(policy) {
        return Ok(None);
    }
    let selected = resolve_selected(ctx, policy)?;
    let owned = policy
        .owned
        .as_ref()
        .map(|predicate| predicate_value(ctx, selected, predicate))
        .transpose()?;
    let assertions = policy
        .assertions
        .iter()
        .map(|predicate| predicate_value(ctx, selected, predicate))
        .collect::<Result<Vec<_>, _>>()?;
    let child = policy
        .child
        .as_ref()
        .map(|child| compile_child_policy(ctx, service_name, child))
        .transpose()?;
    Ok(Some(encode_row_policy(assertions, owned, child)?))
}

fn validate_assertion_count(policy: &RowPolicy) -> Result<(), RuntimeCatalogCompileError> {
    if policy.assertions.len() > 8 {
        return Err(RuntimeCatalogCompileError::path(
            "row policy assertions count",
        ));
    }
    Ok(())
}

fn is_empty_policy(policy: &RowPolicy) -> bool {
    policy.owned.is_none() && policy.assertions.is_empty() && policy.child.is_none()
}

fn resolve_selected(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    policy: &RowPolicy,
) -> Result<Target, RuntimeCatalogCompileError> {
    let output = ctx.operation.output()?;
    if policy.owned.is_none() && policy.assertions.is_empty() {
        return Ok(output);
    }
    super::super::selection::target(*ctx.service, output, ctx.items)
}

fn compile_child_policy(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    service_name: &str,
    child: &crate::overlay::ChildEligibility,
) -> Result<Value, RuntimeCatalogCompileError> {
    let parent = find_parent_service(ctx.checked, service_name, &child.operation)?;
    let parent_operation =
        super::catalog_operation(ctx.services, *ctx.service, child.operation.as_str())?;
    let selected = super::super::selection::target(
        *ctx.service,
        parent_operation.output()?,
        parent.plan().items.as_ref(),
    )?;
    let parent_ctx = RowPolicyCompileCtx {
        operation: &parent_operation,
        items: parent.plan().items.as_ref(),
        ..*ctx
    };
    let predicate = predicate_value(&parent_ctx, selected, &child.predicate)?;
    encode::map([
        (1, Value::Text(child.operation.to_string())),
        (2, predicate),
    ])
}

fn find_parent_service<'a>(
    checked: &'a crate::overlay::CheckedOverlays,
    service_name: &'a str,
    operation_name: &'a crate::overlay::OperationName,
) -> Result<&'a crate::overlay::CallableOperation, RuntimeCatalogCompileError> {
    checked
        .services()
        .iter()
        .filter(|review| review.service() == service_name)
        .flat_map(|review| review.callable())
        .find(|parent| parent.operation() == operation_name.as_str())
        .ok_or_else(|| RuntimeCatalogCompileError::path(operation_name.as_str()))
}

fn encode_row_policy(
    assertions: Vec<Value>,
    owned: Option<Value>,
    child: Option<Value>,
) -> Result<(u32, Value), RuntimeCatalogCompileError> {
    let fields = [(2, Value::List(assertions))];
    Ok((
        22,
        encode::map(
            fields
                .into_iter()
                .chain(owned.map(|value| (1, value)))
                .chain(child.map(|value| (3, value))),
        )?,
    ))
}

fn predicate_value(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    selected: Target,
    predicate: &RowPredicate,
) -> Result<Value, RuntimeCatalogCompileError> {
    match predicate {
        RowPredicate::Absent(operand) => encode::map([
            (1, Value::Int(0)),
            (2, operand_value(ctx, selected, operand)?),
        ]),
        RowPredicate::BooleanEquals { operand, value } => {
            boolean_predicate(ctx, selected, operand, *value)
        }
        RowPredicate::StringNotIn { operand, values } => {
            string_predicate(ctx, selected, operand, values, 3)
        }
        RowPredicate::StringIn { operand, values } => {
            string_predicate(ctx, selected, operand, values, 4)
        }
        RowPredicate::SelectedRequestEquals {
            selected: path,
            request,
            value_type,
            missing,
        } => {
            if *value_type != RowValueType::String {
                return Err(RuntimeCatalogCompileError::path(path.as_str()));
            }
            validate(ctx.service, selected, path.as_str(), *value_type)?;
            validate(
                ctx.service,
                ctx.operation.input()?,
                request.as_str(),
                *value_type,
            )?;
            encode::map([
                (1, Value::Int(2)),
                (2, selected_path(ctx.services, path.as_str())?),
                (3, selected_path(ctx.services, request.as_str())?),
                (4, Value::Int(type_tag(*value_type))),
                (
                    5,
                    Value::Int(match missing {
                        MissingSelected::Reject => 0,
                        MissingSelected::AllowAbsent => 1,
                    }),
                ),
            ])
        }
    }
}

fn boolean_predicate(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    selected: Target,
    operand: &RowOperand,
    value: bool,
) -> Result<Value, RuntimeCatalogCompileError> {
    if operand.value_type != RowValueType::Boolean {
        return Err(RuntimeCatalogCompileError::path(operand.path.as_str()));
    }
    encode::map([
        (1, Value::Int(1)),
        (2, operand_value(ctx, selected, operand)?),
        (3, Value::Bool(value)),
    ])
}

fn string_predicate(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    selected: Target,
    operand: &RowOperand,
    values: &[String],
    tag: i64,
) -> Result<Value, RuntimeCatalogCompileError> {
    if operand.value_type != RowValueType::String {
        return Err(RuntimeCatalogCompileError::path(operand.path.as_str()));
    }
    encode::map([
        (1, Value::Int(tag)),
        (2, operand_value(ctx, selected, operand)?),
        (
            3,
            Value::List(values.iter().cloned().map(Value::Text).collect()),
        ),
    ])
}

fn operand_value(
    ctx: &RowPolicyCompileCtx<'_, '_>,
    selected: Target,
    operand: &RowOperand,
) -> Result<Value, RuntimeCatalogCompileError> {
    let target = match operand.source {
        ContextSource::SelectedItem => selected,
        ContextSource::Request => ctx.operation.input()?,
        ContextSource::Response => ctx.operation.output()?,
    };
    validate(
        ctx.service,
        target,
        operand.path.as_str(),
        operand.value_type,
    )?;
    encode::map([
        (1, Value::Int(super::selection::source_tag(operand.source))),
        (2, selected_path(ctx.services, operand.path.as_str())?),
        (3, Value::Int(type_tag(operand.value_type))),
    ])
}

fn validate(
    service: &Service<'_>,
    target: Target,
    path: &str,
    value_type: RowValueType,
) -> Result<(), RuntimeCatalogCompileError> {
    let inner_target = if path == "$" {
        target
    } else {
        super::super::model_path::resolve(*service, target, path)?.1
    };
    let kind = super::super::model_path::kind(*service, inner_target)?;
    match (value_type, kind) {
        (RowValueType::String, "string" | "enum")
        | (RowValueType::Boolean, "boolean")
        | (RowValueType::Structure, "structure" | "union") => Ok(()),
        _ => Err(RuntimeCatalogCompileError::path(path)),
    }
}

fn type_tag(value: RowValueType) -> i64 {
    match value {
        RowValueType::String => 0,
        RowValueType::Boolean => 1,
        RowValueType::Structure => 2,
    }
}
