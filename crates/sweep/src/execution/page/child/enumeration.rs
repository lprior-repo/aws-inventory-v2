use super::{
    BindingContext, BindingRow, CallablePlan, Context, ExecutionBranch, OperationId,
    PageContextBudget, PlanScope, Region, RegionId, RowContext, ScopeKey, ServiceId, SweepError,
    Value, WorkSpec, binding, consumes_current, input,
};
use crate::input::empty_record;
use inventory_core::record::ContentHash;

pub(super) struct EnumerationRow<'a, 'row> {
    pub row: &'a RowContext<'row>,
    pub branch: Option<&'a ExecutionBranch>,
    pub discovery: &'a bytes::Bytes,
    pub discovery_digest: ContentHash,
}

pub(super) fn expected_scope_for_row(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &EnumerationRow<'_, '_>,
) -> Result<Option<ScopeKey>, SweepError> {
    let binding_row = row.row.bindings();
    let bindings = context.bindings();
    if !eligible(bindings.parent_plan, child, &binding_row, row.branch)? {
        return Ok(None);
    }
    let scope_kind = match row.branch {
        Some(present_branch) => present_branch.scope,
        None => child.scope(),
    };
    let scope_region = child_region(scope_kind, row.row.scope.region(), context.home);
    let request_region = super::super::super::routing::request_region(
        child,
        &scope_region,
        context.home,
        row.branch
            .map(|item_branch| item_branch.discriminator.as_str()),
    )?;
    if !matches!(
        fields(&FieldInputs {
            bindings: &bindings,
            child,
            row: &binding_row,
            branch: row.branch,
            request_region: &request_region,
        })?,
        FieldResolution::Ready(_)
    ) {
        return Ok(None);
    }
    let region = child_region(scope_kind, row.row.scope.region(), context.home);
    scope_for_row(context, child, row, region).map(Some)
}

pub(super) fn child_for_row(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &EnumerationRow<'_, '_>,
    budget: &mut PageContextBudget,
) -> Result<Option<WorkSpec>, SweepError> {
    let binding_row = row.row.bindings();
    let bindings = context.bindings();
    if !eligible(bindings.parent_plan, child, &binding_row, row.branch)? {
        return Ok(None);
    }
    let scope_kind = match row.branch {
        Some(present_branch) => present_branch.scope,
        None => child.scope(),
    };
    let scope_region = child_region(scope_kind, row.row.scope.region(), context.home);
    let request_region = super::super::super::routing::request_region(
        child,
        &scope_region,
        context.home,
        row.branch
            .map(|item_branch| item_branch.discriminator.as_str()),
    )?;
    let resolution = fields(&FieldInputs {
        bindings: &bindings,
        child,
        row: &binding_row,
        branch: row.branch,
        request_region: &request_region,
    })?;
    let fields = match resolution {
        FieldResolution::Absent => return Ok(None),
        FieldResolution::Empty => {
            budget.skip_request();
            return Ok(None);
        }
        FieldResolution::Ready(fields) => fields,
    };
    budget.charge(row.discovery.len())?;
    make_child(context, child, row, fields).map(Some)
}

pub(crate) fn eligible(
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    row: &BindingRow<'_>,
    branch: Option<&ExecutionBranch>,
) -> Result<bool, SweepError> {
    if !child
        .effective_bindings(branch)
        .any(|binding| consumes_current(&binding.source, parent, row.branch))
    {
        return Ok(false);
    }
    crate::row_policy::child(child, branch, parent, row.row, row.ancestry, row.branch)
}

pub(crate) enum FieldResolution {
    Ready(Vec<input::InputField>),
    Absent,
    Empty,
}

pub(crate) struct FieldInputs<'a, 'catalog> {
    pub bindings: &'a BindingContext<'a, 'catalog>,
    pub child: &'a CallablePlan<'catalog>,
    pub row: &'a BindingRow<'a>,
    pub branch: Option<&'a ExecutionBranch>,
    pub request_region: &'a RegionId,
}

pub(crate) fn fields(inputs: &FieldInputs<'_, '_>) -> Result<FieldResolution, SweepError> {
    let mut fields = Vec::new();
    for binding in inputs.child.effective_bindings(inputs.branch) {
        let (_, value) = binding::resolve(inputs.bindings, inputs.request_region, inputs.row, &binding.source)?;
        match value {
            None => return Ok(FieldResolution::Absent),
            Some(Value::Text(text)) if text.is_empty() => return Ok(FieldResolution::Empty),
            Some(present_value) => {
                fields.try_reserve(1)?;
                fields.push(input::InputField {
                    path: binding.path.clone(),
                    value: present_value,
                });
            }
        }
    }
    Ok(FieldResolution::Ready(fields))
}

pub(crate) fn child_region(scope: PlanScope, parent: &Region, home: &RegionId) -> Region {
    match scope {
        PlanScope::Account => Region::Global,
        PlanScope::HomeRegion => Region::Regional(home.clone()),
        PlanScope::Region => match parent {
            Region::Global => Region::Regional(home.clone()),
            Region::Regional(region) => Region::Regional(region.clone()),
        },
    }
}

fn make_child(
    context: &Context<'_, '_>,
    plan: &CallablePlan<'_>,
    row: &EnumerationRow<'_, '_>,
    fields: Vec<input::InputField>,
) -> Result<WorkSpec, SweepError> {
    let region = child_region(
        match row.branch {
            Some(present_branch) => present_branch.scope,
            None => plan.scope(),
        },
        row.row.scope.region(),
        context.home,
    );
    let scope = scope_for_row(context, plan, row, region)?;
    let bindings = input::merge_input(&empty_record()?, &fields)?.into_bytes();
    WorkSpec::new(context.sweep.clone(), scope, None, bindings)?
        .with_shared_context(row.discovery.clone())
        .map_err(SweepError::from)
}

fn scope_for_row(
    context: &Context<'_, '_>,
    plan: &CallablePlan<'_>,
    row: &EnumerationRow<'_, '_>,
    region: Region,
) -> Result<ScopeKey, SweepError> {
    let parent = row.row.parent.or_else(|| row.row.scope.parent()).cloned();
    let mut scope = ScopeKey::new(
        context.account.clone(),
        region,
        ServiceId::parse(plan.service_name())?,
        OperationId::parse(plan.operation_name())?,
        parent,
    )?;
    if let Some(present_branch) = row
        .branch
        .map(|present_branch_2| present_branch_2.discriminator.as_str())
    {
        scope = scope.with_branch(present_branch.to_owned())?;
    }
    Ok(scope.with_context(row.discovery_digest))
}
