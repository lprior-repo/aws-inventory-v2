use super::metadata::IndexedFields;
use super::{CallablePlan, PlanParts, RuntimeCatalogError, metadata, tags, validation};
use crate::{
    catalog::{
        Service, Target,
        runtime::{
            BindingSource, ChildEligibilityPlan, ContextSource, MissingSelected, RowOperandPlan,
            RowPolicyPlan, RowPredicatePlan, RowValueType,
        },
    },
    record::{FieldId, ValueRef},
};

pub(super) fn read(fields: &IndexedFields<'_, 27>) -> Result<RowPolicyPlan, RuntimeCatalogError> {
    let Some(value) = fields.get(22)? else {
        return Ok(RowPolicyPlan::default());
    };
    read_value(&value)
}

pub(super) fn read_value(value: &ValueRef<'_>) -> Result<RowPolicyPlan, RuntimeCatalogError> {
    let fields = super::map(*value)?;
    metadata::only_fields(fields, &[1, 2, 3])?;
    let owned = fields
        .get_field(FieldId::new(1)?)?
        .as_ref()
        .map(predicate)
        .transpose()?;
    let assertions =
        metadata::bounded(metadata::list(fields, 2)?, predicate, 8)?.into_boxed_slice();
    let child = fields
        .get_field(FieldId::new(3)?)?
        .map(|item_value| {
            let resolved_fields = super::map(item_value)?;
            metadata::only_fields(resolved_fields, &[1, 2])?;
            let operation = metadata::text(resolved_fields, 1)?;
            if operation.is_empty() || operation.len() > 256 {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok::<_, RuntimeCatalogError>(ChildEligibilityPlan {
                operation: operation.into_boxed_str(),
                predicate: predicate(&metadata::field(resolved_fields, 2)?)?,
            })
        })
        .transpose()?;
    Ok(RowPolicyPlan {
        owned,
        assertions,
        child,
    })
}

fn predicate(value: &ValueRef<'_>) -> Result<RowPredicatePlan, RuntimeCatalogError> {
    let fields = super::map(*value)?;
    match metadata::integer(fields, 1)? {
        0 => {
            metadata::only_fields(fields, &[1, 2])?;
            Ok(RowPredicatePlan::Absent(operand(&metadata::field(
                fields, 2,
            )?)?))
        }
        1 => {
            metadata::only_fields(fields, &[1, 2, 3])?;
            let ValueRef::Bool(bool_value) = metadata::field(fields, 3)? else {
                return Err(RuntimeCatalogError::Capability);
            };
            let operand = operand_typed(fields, RowValueType::Boolean)?;
            Ok(RowPredicatePlan::BooleanEquals {
                operand,
                value: bool_value,
            })
        }
        2 => {
            metadata::only_fields(fields, &[1, 2, 3, 4, 5])?;
            let value_type = value_type(metadata::integer(fields, 4)?)?;
            if value_type != RowValueType::String {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok(RowPredicatePlan::SelectedRequestEquals {
                selected: metadata::selected_path(metadata::list(fields, 2)?)?,
                request: metadata::selected_path(metadata::list(fields, 3)?)?,
                value_type,
                missing: metadata::choose(
                    metadata::integer(fields, 5)?,
                    &[
                        (0, MissingSelected::Reject),
                        (1, MissingSelected::AllowAbsent),
                    ],
                )?,
            })
        }
        3 => {
            metadata::only_fields(fields, &[1, 2, 3])?;
            let operand = operand_typed(fields, RowValueType::String)?;
            let values = string_values(fields)?;
            Ok(RowPredicatePlan::StringNotIn {
                operand,
                values: values.into_boxed_slice(),
            })
        }
        4 => {
            metadata::only_fields(fields, &[1, 2, 3])?;
            let operand = operand_typed(fields, RowValueType::String)?;
            let values = string_values(fields)?;
            Ok(RowPredicatePlan::StringIn {
                operand,
                values: values.into_boxed_slice(),
            })
        }
        _ => Err(RuntimeCatalogError::Capability),
    }
}

fn operand_typed(
    fields: crate::record::MapRef<'_>,
    value_type: RowValueType,
) -> Result<RowOperandPlan, RuntimeCatalogError> {
    let operand = operand(&metadata::field(fields, 2)?)?;
    if operand.value_type != value_type {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(operand)
}

fn string_values(fields: crate::record::MapRef<'_>) -> Result<Vec<Box<str>>, RuntimeCatalogError> {
    let values = metadata::bounded(metadata::list(fields, 3)?, string_predicate_value, 8)?;
    if values.is_empty() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(values)
}

fn string_predicate_value(value: &ValueRef<'_>) -> Result<Box<str>, RuntimeCatalogError> {
    match *value {
        ValueRef::Text(text_value)
            if !text_value.is_empty()
                && text_value.len() <= 256
                && text_value.bytes().all(|byte| byte.is_ascii_graphic()) =>
        {
            Ok(text_value.into())
        }
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_)
        | ValueRef::Map(_) => Err(RuntimeCatalogError::Capability),
    }
}

fn operand(value: &ValueRef<'_>) -> Result<RowOperandPlan, RuntimeCatalogError> {
    let fields = super::map(*value)?;
    metadata::only_fields(fields, &[1, 2, 3])?;
    Ok(RowOperandPlan {
        source: super::selection::source(metadata::integer(fields, 1)?)?,
        path: metadata::selected_path(metadata::list(fields, 2)?)?,
        value_type: value_type(metadata::integer(fields, 3)?)?,
    })
}

fn value_type(value: i64) -> Result<RowValueType, RuntimeCatalogError> {
    metadata::choose(
        value,
        &[
            (0, RowValueType::String),
            (1, RowValueType::Boolean),
            (2, RowValueType::Structure),
        ],
    )
}

pub(super) fn validate(parts: &PlanParts<'_>) -> Result<(), RuntimeCatalogError> {
    let policies = std::iter::once(&parts.row_policy).chain(
        parts
            .branches
            .iter()
            .filter_map(|branch| branch.row_policy.as_ref()),
    );
    if !policies
        .clone()
        .any(|policy| policy.owned.is_some() || !policy.assertions.is_empty())
    {
        return Ok(());
    }
    let selected = tags::selected_item(parts.service, parts.operation, &parts.items)?;
    policies
        .flat_map(|policy| policy.owned.iter().chain(policy.assertions.iter()))
        .try_for_each(|predicate| {
            validate_predicate(&parts.service, &parts.operation, selected, predicate)
        })
}

fn validate_predicate(
    service: &Service<'_>,
    operation: &crate::catalog::Operation<'_>,
    selected: Target,
    predicate: &RowPredicatePlan,
) -> Result<(), RuntimeCatalogError> {
    match predicate {
        RowPredicatePlan::Absent(operand) | RowPredicatePlan::BooleanEquals { operand, .. } => {
            let target = operand_target(operation, selected, operand.source)?;
            validate_type(service, target, &operand.path, operand.value_type)
        }
        RowPredicatePlan::StringNotIn { operand, .. }
        | RowPredicatePlan::StringIn { operand, .. } => {
            if operand.value_type != RowValueType::String {
                return Err(RuntimeCatalogError::Capability);
            }
            let target = operand_target(operation, selected, operand.source)?;
            validate_type(service, target, &operand.path, RowValueType::String)
        }
        RowPredicatePlan::SelectedRequestEquals {
            selected: path,
            request,
            value_type,
            ..
        } => {
            validate_type(service, selected, path, *value_type)?;
            validate_type(service, operation.input()?, request, *value_type)
        }
    }
}

fn operand_target(
    operation: &crate::catalog::Operation<'_>,
    selected: Target,
    source: ContextSource,
) -> Result<Target, RuntimeCatalogError> {
    match source {
        ContextSource::SelectedItem => Ok(selected),
        ContextSource::Request => operation.input().map_err(Into::into),
        ContextSource::Response => operation.output().map_err(Into::into),
    }
}

fn validate_type(
    service: &Service<'_>,
    target: Target,
    path: &[FieldId],
    value_type: RowValueType,
) -> Result<(), RuntimeCatalogError> {
    let kind = tags::target_kind(service, tags::resolve(service, target, path)?)?;
    if (value_type == RowValueType::String && validation::text_kind(kind))
        || matches!(
            (value_type, kind),
            (RowValueType::Boolean, "boolean") | (RowValueType::Structure, "structure" | "union")
        )
    {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

pub(super) fn validate_parents(
    plans: &[CallablePlan<'_>],
    indices: &super::dependencies::PlanIndex<'_>,
) -> Result<(), RuntimeCatalogError> {
    plans.iter().try_for_each(|plan| {
        std::iter::once((None, plan.row_policy()))
            .chain(plan.branches().iter().filter_map(|branch| {
                branch
                    .row_policy
                    .as_ref()
                    .map(|policy| (Some(branch), policy))
            }))
            .try_for_each(|(branch, policy)| {
                let Some(child) = &policy.child else {
                    return Ok(());
                };
                if branch.is_some()
                    && plan
                        .row_policy()
                        .child
                        .as_ref()
                        .is_some_and(|base| base.operation != child.operation)
                {
                    return Err(RuntimeCatalogError::Capability);
                }
                let source = indices
                    .get(plan.service_name(), child.operation.as_ref())
                    .and_then(|index| plans.get(index))
                    .ok_or(RuntimeCatalogError::Capability)?;
                if !plan
                    .bindings()
                    .iter()
                    .chain(
                        plan.branches()
                            .iter()
                            .filter(|candidate| {
                                branch.is_none_or(|active| {
                                    active.discriminator == candidate.discriminator
                                })
                            })
                            .flat_map(|item_branch| item_branch.bindings.iter()),
                    )
                    .any(|binding| consumes(&binding.source, source))
                {
                    return Err(RuntimeCatalogError::Capability);
                }
                let selected =
                    tags::selected_item(source.service(), source.operation(), source.items())?;
                validate_predicate(
                    &source.service(),
                    &source.operation(),
                    selected,
                    &child.predicate,
                )?;
                projected(source, &child.predicate)
            })
    })
}
fn projected(
    source: &CallablePlan<'_>,
    predicate: &RowPredicatePlan,
) -> Result<(), RuntimeCatalogError> {
    match predicate {
        RowPredicatePlan::Absent(operand)
        | RowPredicatePlan::BooleanEquals { operand, .. }
        | RowPredicatePlan::StringNotIn { operand, .. }
        | RowPredicatePlan::StringIn { operand, .. } => {
            projected_path(source, operand.source, &operand.path)
        }
        RowPredicatePlan::SelectedRequestEquals { request, .. } => {
            projected_path(source, ContextSource::Request, request)
        }
    }
}

fn projected_path(
    source: &CallablePlan<'_>,
    namespace: ContextSource,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    let projection = source.context_projection();
    let paths = match namespace {
        ContextSource::SelectedItem => return Ok(()),
        ContextSource::Request => &projection.request,
        ContextSource::Response => &projection.response,
    };
    if paths.iter().any(|candidate| candidate.as_ref() == path) {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn consumes(binding: &BindingSource, source: &CallablePlan<'_>) -> bool {
    super::producers(binding).any(|(service, operation)| {
        service == source.service_name() && operation == source.operation_name()
    })
}
