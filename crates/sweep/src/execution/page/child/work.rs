use super::super::assembly::MAX_PAGE_CHILDREN;
#[cfg(test)]
use super::{AccountId, ConsumerIndex, RegionId, SweepId};
use super::{
    CallablePlan, Context, DiscoveryContext, ExecutionBranch, PageContextBudget, PlanPurpose,
    Record, RecordRead, ResourceKey, RowContext, ScopeKey, SweepError, WorkSpec, enumeration,
};
use inventory_core::catalog::runtime::StageId;
use inventory_core::record::ContentHash;

pub(in crate::execution::page) struct WorkBatch<'a, T: AsRef<ResourceKey>> {
    pub observations: &'a [T],
    pub request: &'a Record,
    pub contexts: &'a [DiscoveryContext],
    pub scope: &'a ScopeKey,
}

struct BoundRow<'a> {
    row: RowContext<'a>,
    observation: Option<&'a ResourceKey>,
    request: &'a Record,
    discovery: &'a bytes::Bytes,
    discovery_digest: ContentHash,
    producer: Option<StageId>,
}

pub(in crate::execution::page) struct ChildWorkContext<'a, R, B, F>
where
    R: RecordRead,
    B: AsRef<ResourceKey>,
    F: FnMut(&dyn RecordRead, &DiscoveryContext, &mut [WorkSpec]) -> Result<(), SweepError>,
{
    pub context: &'a Context<'a, 'a>,
    pub rows: &'a [R],
    pub batch: WorkBatch<'a, B>,
    pub budget: &'a mut PageContextBudget,
    pub observe: F,
}

pub(in crate::execution::page) fn work_with_row_children<R, B, F>(
    work: ChildWorkContext<'_, R, B, F>,
) -> Result<(Vec<WorkSpec>, Vec<ScopeKey>), SweepError>
where
    R: RecordRead,
    B: AsRef<ResourceKey>,
    F: FnMut(&dyn RecordRead, &DiscoveryContext, &mut [WorkSpec]) -> Result<(), SweepError>,
{
    let ChildWorkContext { context, rows, batch, budget, observe } = work;
    let mut observe = observe;
    let producer = context.consumers.stage_id(
        context.parent_plan.service_name(),
        context.parent_plan.operation_name(),
        batch.scope.branch(),
    );
    let leaf = producer.is_some_and(|stage| context.consumers.consumers(stage).next().is_none());
    let mut children = Vec::new();
    let mut expected = Vec::new();
    rows.iter().enumerate().try_for_each(|(ordinal, row)| {
        let start = children.len();
        let ancestry = batch
            .contexts
            .get(ordinal)
            .ok_or(SweepError::Operation("discovery item context is absent"))?;
        if leaf {
            return observe(row, ancestry, &mut []);
        }
        let (discovery, discovery_digest) = ancestry
            .encode_with_discriminator()
            .map_err(|_| SweepError::Operation("discovery ancestry encoding failed"))?;
        let converted_discovery = bytes::Bytes::from(discovery);
        let observation = batch.observations.get(ordinal).map(AsRef::as_ref);
        let bound = BoundRow {
            row: row_context(row, observation, batch.scope, ancestry),
            observation,
            request: batch.request,
            discovery: &converted_discovery,
            discovery_digest,
            producer,
        };
        append_candidates(context, &bound, budget, &mut children, &mut expected)?;
        let added = children
            .get_mut(start..)
            .ok_or(SweepError::Operation("child work range is absent"))?;
        observe(row, ancestry, added)
    })?;
    reconcile_scopes(&expected, &children)?;
    Ok((children, expected))
}

pub(in crate::execution::page) fn reconcile_scopes(
    expected: &[ScopeKey],
    children: &[WorkSpec],
) -> Result<(), SweepError> {
    let mut inner_expected = expected.to_vec();
    inner_expected.sort();
    if inner_expected
        .windows(2)
        .any(|pair| matches!(pair, [first, second] if first == second))
    {
        return Err(SweepError::Operation(
            "planned child scope identities are not unique",
        ));
    }
    let mut actual = children
        .iter()
        .map(|child| child.scope().clone())
        .collect::<Vec<_>>();
    actual.sort();
    if actual
        .windows(2)
        .any(|pair| matches!(pair, [first, second] if first == second))
        || actual != inner_expected
    {
        return Err(SweepError::Operation(
            "planned child scopes differ from emitted child scopes",
        ));
    }
    Ok(())
}
fn append_candidates(
    context: &Context<'_, '_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) -> Result<(), SweepError> {
    for_each_candidate(context, row.producer, row.row.scope.branch(), |child| {
        append_candidate(context, child, row, budget, (children, expected))
    })
}

fn for_each_candidate(
    context: &Context<'_, '_>,
    producer: Option<StageId>,
    branch: Option<&str>,
    mut visit: impl FnMut(&CallablePlan<'_>) -> Result<(), SweepError>,
) -> Result<(), SweepError> {
    if let Some(present_producer) = producer {
        for id in context.consumers.consumers(present_producer) {
            let child = context
                .consumers
                .plan(id)
                .ok_or(SweepError::Operation("indexed child plan is absent"))?;
            visit(child)?;
        }
    } else {
        for child in context.consumers.candidates_for_branch(
            context.parent_plan.service_name(),
            context.parent_plan.operation_name(),
            branch,
        ) {
            visit(child)?;
        }
    }
    Ok(())
}

fn row_context<'a>(
    row: &'a dyn RecordRead,
    observation: Option<&'a ResourceKey>,
    scope: &'a ScopeKey,
    ancestry: &'a DiscoveryContext,
) -> RowContext<'a> {
    RowContext {
        row,
        parent: observation,
        scope,
        ancestry,
    }
}

fn append_candidate(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    (children, expected): (&mut Vec<WorkSpec>, &mut Vec<ScopeKey>),
) -> Result<(), SweepError> {
    if context.listed_versions
        && child.service_name() == "lambda"
        && child.operation_name() == "ListVersionsByFunction"
        && child.resource_emissions().len() == 1
        && child.kind().as_str() == "AWS::Lambda::Version"
    {
        return Ok(());
    }
    if context.listed_versions
        && context.parent_plan.service_name() == "lambda"
        && context.parent_plan.operation_name() == "ListFunctions"
        && child.service_name() == "lambda"
        && child.operation_name() == "GetFunctionConfiguration"
        && child.resource_emissions().len() == 1
        && child.kind().as_str() == "AWS::Lambda::Function"
    {
        return Ok(());
    }
    match child.purpose() {
        PlanPurpose::Enumeration => {
            append_enumeration(context, child, row, budget, (children, expected))
        }
        PlanPurpose::TagEndpoint(_) => {
            append_tags(context, child, row, budget, (children, expected))
        }
        PlanPurpose::AccountIdentity { .. }
        | PlanPurpose::RegionDiscovery { .. }
        | PlanPurpose::EndpointDiscovery => Ok(()),
    }
}

fn append_enumeration(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    (children, expected): (&mut Vec<WorkSpec>, &mut Vec<ScopeKey>),
) -> Result<(), SweepError> {
    for branch in branches_or_none(child) {
        let enumeration_row = enumeration::EnumerationRow {
            row: &row.row,
            branch,
            discovery: row.discovery,
            discovery_digest: row.discovery_digest,
        };
        let expected_scope = enumeration::expected_scope_for_row(context, child, &enumeration_row)?;
        let work = enumeration::child_for_row(context, child, &enumeration_row, budget)?;
        if expected_scope.as_ref() != work.as_ref().map(WorkSpec::scope) {
            return Err(SweepError::Operation(
                "independent child expectation differs from emitted child",
            ));
        }
        if let Some(scope) = expected_scope {
            expected.push(scope);
        }
        if let Some(present_work) = work {
            push(children, present_work)?;
        }
    }
    Ok(())
}

fn append_tags(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    (children, expected): (&mut Vec<WorkSpec>, &mut Vec<ScopeKey>),
) -> Result<(), SweepError> {
    if row.observation.is_none() {
        return Ok(());
    }
    let target_stage = target_stage(child, row.row.scope.branch());
    for branch in branches_or_none(child).filter(|branch| {
        target_stage.is_none_or(|source| {
            branch.is_some_and(|item_branch| item_branch.discriminator.as_str() == source)
        })
    }) {
        append_tag_branch(TagBranchContext { context, child, row, branch, budget, children, expected })?;
    }
    Ok(())
}

fn branches_or_none<'a>(
    child: &'a CallablePlan<'_>,
) -> impl Iterator<Item = Option<&'a ExecutionBranch>> {
    let branches = child.branches();
    branches
        .iter()
        .map(Some)
        .chain(branches.is_empty().then_some(None))
}

fn target_stage<'a>(child: &CallablePlan<'_>, source: Option<&'a str>) -> Option<&'a str> {
    source.filter(|item_source| {
        child
            .branches()
            .iter()
            .any(|target| target.discriminator.as_str() == *item_source)
    })
}

struct TagBranchContext<'a> {
    context: &'a Context<'a, 'a>,
    child: &'a CallablePlan<'a>,
    row: &'a BoundRow<'a>,
    branch: Option<&'a ExecutionBranch>,
    budget: &'a mut PageContextBudget,
    children: &'a mut Vec<WorkSpec>,
    expected: &'a mut Vec<ScopeKey>,
}

fn append_tag_branch(tag: TagBranchContext<'_>) -> Result<(), SweepError> {
    let TagBranchContext { context, child, row, branch, budget, children, expected } = tag;
    if !selected_tag_row(context, child, row, branch)? {
        return Ok(());
    }
    let Some(observation) = row.observation else {
        return Ok(());
    };
    let tag_context = tag_context(context, child, row, branch);
    if let Some(mut work) =
        super::super::tag_endpoint::child_work(&tag_context, row.row.row, observation, budget)?
    {
        work.mark_scope_member(observation.id.clone());
        expected.push(work.scope().clone());
        push(children, work)?;
    }
    Ok(())
}

fn selected_tag_row(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    branch: Option<&ExecutionBranch>,
) -> Result<bool, SweepError> {
    crate::row_policy::child(
        child,
        branch,
        context.parent_plan,
        row.row.row,
        row.row.ancestry,
        row.row.scope.branch(),
    )
}

fn tag_context<'a, 'catalog>(
    context: &'a Context<'_, 'catalog>,
    child: &'a CallablePlan<'catalog>,
    row: &'a BoundRow<'_>,
    branch: Option<&'a ExecutionBranch>,
) -> super::super::tag_endpoint::ChildContext<'a, 'catalog> {
    super::super::tag_endpoint::ChildContext {
        parent_plan: context.parent_plan,
        plan: child,
        request: row.request,
        sweep: context.sweep,
        discovery: row.discovery,
        discovery_digest: row.discovery_digest,
        branch,
    }
}

fn push(children: &mut Vec<WorkSpec>, work: WorkSpec) -> Result<(), SweepError> {
    if children.len() >= MAX_PAGE_CHILDREN {
        return Err(SweepError::Operation(
            "page exceeds the atomic child-work bound",
        ));
    }
    children.try_reserve(1)?;
    children.push(work);
    Ok(())
}

#[cfg(test)]
mod stage_tests;
