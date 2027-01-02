use super::{
    BindingContext, BindingRow, BindingSource, CallablePlan, Context, FieldId, RecordRead,
    RegionId, RowContext, SweepError, Value, ValueRef, eligibility, input, record,
};
use inventory_core::catalog::runtime::{BindingAlternativePlan, ContextSource};

pub(crate) fn consumes_current(
    source: &BindingSource,
    parent: &CallablePlan<'_>,
    branch: Option<&str>,
) -> bool {
    let mut chain = TransformedChain::new(source);
    chain
        .find_map(|candidate| terminal_consumes_current(candidate, parent, branch))
        .unwrap_or(false)
}

struct TransformedChain<'a> {
    next_source: Option<&'a BindingSource>,
}

impl<'a> TransformedChain<'a> {
    const fn new(source: &'a BindingSource) -> Self {
        Self {
            next_source: Some(source),
        }
    }
}

impl<'a> Iterator for TransformedChain<'a> {
    type Item = &'a BindingSource;

    fn next(&mut self) -> Option<Self::Item> {
        let source = self.next_source?;
        self.next_source = match source {
            BindingSource::Transformed {
                source: matched_source,
                ..
            } => Some(matched_source.as_ref()),
            _ => None,
        };
        Some(source)
    }
}

fn terminal_consumes_current(
    source: &BindingSource,
    parent: &CallablePlan<'_>,
    branch: Option<&str>,
) -> Option<bool> {
    match source {
        BindingSource::ParentIdentity { .. } => Some(true),
        BindingSource::ContextFromBranch {
            service,
            operation,
            branch: producer_branch,
            ..
        } => Some(
            matches_producer(service, operation, parent)
                && branch == Some(producer_branch.as_ref()),
        ),
        BindingSource::Alternatives(alternatives) => Some(alternatives.iter().any(|alternative| {
            matches_producer(&alternative.service, &alternative.operation, parent)
        })),
        BindingSource::Transformed { .. } => None,
        BindingSource::Operation {
            service, operation, ..
        }
        | BindingSource::OperationArn {
            service, operation, ..
        }
        | BindingSource::OperationUrl {
            service, operation, ..
        }
        | BindingSource::Context {
            service, operation, ..
        } => Some(matches_producer(service, operation, parent)),
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Fixed(_) => Some(false),
    }
}

fn matches_producer(service: &str, operation: &str, parent: &CallablePlan<'_>) -> bool {
    service == parent.service_name() && operation == parent.operation_name()
}

pub(crate) fn resolve_binding(
    context: &Context<'_, '_>,
    request_region: &RegionId,
    row: &RowContext<'_>,
    source: &BindingSource,
) -> Result<(bool, Option<Value>), SweepError> {
    resolve(&context.bindings(), request_region, &row.bindings(), source)
}

pub(super) fn resolve(
    context: &BindingContext<'_, '_>,
    request_region: &RegionId,
    row: &BindingRow<'_>,
    source: &BindingSource,
) -> Result<(bool, Option<Value>), SweepError> {
    match source {
        BindingSource::Account => Ok((false, Some(account_value(context)?))),
        BindingSource::AccountList => Ok((false, Some(Value::List(vec![account_value(context)?])))),
        BindingSource::Region => Ok((false, Some(region_value(request_region)))),
        BindingSource::RegionList => {
            Ok((false, Some(Value::List(vec![region_value(request_region)]))))
        }
        BindingSource::Fixed(value) => Ok((false, Some(crate::input::fixed_input::value(value)?))),
        BindingSource::ParentIdentity { path } => row_value(row.row, path),
        BindingSource::Alternatives(alternatives) => alternative(context, row, alternatives),
        BindingSource::Transformed {
            source: matched_source,
            transform,
        } => transformed(context, request_region, row, matched_source, transform),
        BindingSource::ContextFromBranch {
            service,
            operation,
            branch,
            source: origin,
            path,
        } => stage_value(context, row, (service, operation, branch), *origin, path),
        BindingSource::Context {
            service,
            operation,
            source: inner_source,
            path,
        } => ancestor_value(context, row, (service, operation), inner_source, path),
        BindingSource::Operation {
            service,
            operation,
            path,
        } => operation_value(context, row, service, operation, path),
        BindingSource::OperationArn { .. } | BindingSource::OperationUrl { .. }
            if !consumes_current(source, context.parent_plan, row.branch) =>
        {
            Ok((false, None))
        }
        BindingSource::OperationArn {
            path,
            arn_service,
            resource_kind,
            ..
        } => arn_value(context, row, path, arn_service, *resource_kind),
        BindingSource::OperationUrl { path, .. } => trusted_url(context, request_region, row, path),
    }
}

fn account_value(context: &BindingContext<'_, '_>) -> Result<Value, SweepError> {
    context
        .account
        .map(|account| Value::Text(String::from(account.as_str())))
        .ok_or(SweepError::Operation(
            "child account binding requires caller identity",
        ))
}

fn region_value(region: &RegionId) -> Value {
    Value::Text(String::from(region.as_str()))
}

fn operation_value(
    context: &BindingContext<'_, '_>,
    row: &BindingRow<'_>,
    service: &str,
    operation: &str,
    path: &[FieldId],
) -> Result<(bool, Option<Value>), SweepError> {
    if matches_producer(service, operation, context.parent_plan) {
        return row_value(row.row, path);
    }
    ancestor_value(
        context,
        row,
        (service, operation),
        &ContextSource::SelectedItem,
        path,
    )
}

fn arn_value(
    context: &BindingContext<'_, '_>,
    row: &BindingRow<'_>,
    path: &[FieldId],
    arn_service: &str,
    resource_kind: inventory_core::catalog::runtime::ArnResourceKind,
) -> Result<(bool, Option<Value>), SweepError> {
    eligibility::value(
        row.row,
        path,
        arn_service,
        resource_kind,
        (context.account, row.region),
    )
    .map(|value| (true, value))
}

fn transformed(
    context: &BindingContext<'_, '_>,
    request_region: &RegionId,
    row: &BindingRow<'_>,
    source: &BindingSource,
    transform: &inventory_core::catalog::runtime::BindingTransform,
) -> Result<(bool, Option<Value>), SweepError> {
    let (dependent, value) = resolve(context, request_region, row, source)?;
    Ok((
        dependent,
        value
            .map(|item_value| input::transform_value(item_value, transform))
            .transpose()?,
    ))
}

fn alternative(
    context: &BindingContext<'_, '_>,
    row: &BindingRow<'_>,
    alternatives: &[BindingAlternativePlan],
) -> Result<(bool, Option<Value>), SweepError> {
    let Some(alternative) = producer_match(context.parent_plan, alternatives) else {
        return Ok((false, None));
    };
    if alternative.source == ContextSource::SelectedItem {
        return row_value(row.row, &alternative.path);
    }
    let value = row
        .ancestry
        .value(&inventory_core::inventory::DiscoveryValueQuery {
            service: &alternative.service,
            operation: &alternative.operation,
            branch: None,
            source: alternative.source,
            path: &alternative.path,
        })
        .map_err(|_| SweepError::Operation("reviewed alternative binding is invalid"))?;
    resolved(true, value)
}

fn producer_match<'a>(
    parent: &CallablePlan<'_>,
    alternatives: &'a [BindingAlternativePlan],
) -> Option<&'a BindingAlternativePlan> {
    alternatives
        .iter()
        .find(|alternative| matches_producer(&alternative.service, &alternative.operation, parent))
}

fn stage_value(
    context: &BindingContext<'_, '_>,
    row: &BindingRow<'_>,
    (service, operation, branch): (&str, &str, &str),
    source: ContextSource,
    path: &[FieldId],
) -> Result<(bool, Option<Value>), SweepError> {
    let current =
        matches_producer(service, operation, context.parent_plan) && row.branch == Some(branch);
    let value = row
        .ancestry
        .value(&inventory_core::inventory::DiscoveryValueQuery {
            service,
            operation,
            branch: Some(branch),
            source,
            path,
        })
        .map_err(|_| SweepError::Operation("reviewed stage binding is invalid"))?;
    resolved(current, value)
}

fn ancestor_value(
    context: &BindingContext<'_, '_>,
    row: &BindingRow<'_>,
    (service, operation): (&str, &str),
    source: &ContextSource,
    path: &[FieldId],
) -> Result<(bool, Option<Value>), SweepError> {
    let current = matches_producer(service, operation, context.parent_plan);
    let value = row
        .ancestry
        .value(&inventory_core::inventory::DiscoveryValueQuery {
            service,
            operation,
            branch: None,
            source: *source,
            path,
        })
        .map_err(|_| SweepError::Operation("reviewed ancestor binding is invalid"))?;
    resolved(current, value)
}

fn trusted_url(
    context: &BindingContext<'_, '_>,
    request_region: &RegionId,
    row: &BindingRow<'_>,
    path: &[FieldId],
) -> Result<(bool, Option<Value>), SweepError> {
    let Some(ValueRef::Text(url)) = record::path_value(row.row.root(), path)? else {
        return Err(SweepError::Operation(
            "reviewed parent URL is missing or not text",
        ));
    };
    let trusted = record::IdentityContext {
        account: context.account.ok_or(SweepError::Operation(
            "reviewed parent URL requires caller identity",
        ))?,
        region: request_region,
    };
    record::trusted_arn::queue_url(url, &trusted)?;
    Ok((true, Some(Value::Text(url.to_owned()))))
}

fn resolved(
    current: bool,
    value: Option<ValueRef<'_>>,
) -> Result<(bool, Option<Value>), SweepError> {
    match value {
        None | Some(ValueRef::Null) => Ok((current, None)),
        Some(present_value) => Ok((current, Some(present_value.to_value()?))),
    }
}

pub(super) fn row_value(
    row: &dyn RecordRead,
    path: &[FieldId],
) -> Result<(bool, Option<Value>), SweepError> {
    resolved(true, record::path_value(row.root(), path)?)
}
