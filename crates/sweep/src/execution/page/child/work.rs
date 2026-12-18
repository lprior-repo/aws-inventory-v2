use super::*;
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

pub(in crate::execution::page) fn work(
    context: &Context<'_, '_>,
    rows: &[impl RecordRead],
    observations: &[impl AsRef<ResourceKey>],
    request: &Record,
    contexts: &[DiscoveryContext],
    scope: &ScopeKey,
    budget: &mut PageContextBudget,
) -> Result<Vec<WorkSpec>, SweepError> {
    work_with_row_children(
        context,
        rows,
        WorkBatch {
            observations,
            request,
            contexts,
            scope,
        },
        budget,
        |_, _, _| Ok(()),
    )
    .map(|(children, _)| children)
}

pub(in crate::execution::page) fn work_with_row_children(
    context: &Context<'_, '_>,
    rows: &[impl RecordRead],
    batch: WorkBatch<'_, impl AsRef<ResourceKey>>,
    budget: &mut PageContextBudget,
    mut observe: impl FnMut(
        &dyn RecordRead,
        &DiscoveryContext,
        &mut [WorkSpec],
    ) -> Result<(), SweepError>,
) -> Result<(Vec<WorkSpec>, Vec<ScopeKey>), SweepError> {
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
        let discovery = bytes::Bytes::from(discovery);
        let observation = batch.observations.get(ordinal).map(AsRef::as_ref);
        let bound = BoundRow {
            row: row_context(row, observation, batch.scope, ancestry),
            observation,
            request: batch.request,
            discovery: &discovery,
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
    let mut expected = expected.to_vec();
    expected.sort();
    if expected.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(SweepError::Operation("planned child scope identities are not unique"));
    }
    let mut actual = children.iter().map(|child| child.scope().clone()).collect::<Vec<_>>();
    actual.sort();
    if actual.windows(2).any(|pair| pair[0] == pair[1]) || actual != expected {
        return Err(SweepError::Operation("planned child scopes differ from emitted child scopes"));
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
        append_candidate(context, child, row, budget, children, expected)
    })
}

fn for_each_candidate(
    context: &Context<'_, '_>,
    producer: Option<StageId>,
    branch: Option<&str>,
    mut visit: impl FnMut(&CallablePlan<'_>) -> Result<(), SweepError>,
) -> Result<(), SweepError> {
    if let Some(producer) = producer {
        for id in context.consumers.consumers(producer) {
            let child = context
                .consumers
                .plan(id)
                .ok_or(SweepError::Operation("indexed child plan is absent"))?;
            visit(child)?;
        }
    } else {
        // Preserve the original aggregate/unknown-stage query behavior. Validated
        // production pages resolve a stage once for the entire row batch.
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
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) -> Result<(), SweepError> {
    if context.listed_versions
        && child.service_name() == "lambda"
        && child.operation_name() == "ListVersionsByFunction"
        && child.resource_emissions().len() == 1
        && child.kind().as_str() == "AWS::Lambda::Version"
    {
        return Ok(());
    }
    match child.purpose() {
        PlanPurpose::Enumeration => append_enumeration(context, child, row, budget, children, expected),
        PlanPurpose::TagEndpoint(_) => append_tags(context, child, row, budget, children, expected),
        _ => Ok(()),
    }
}

fn append_enumeration(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) -> Result<(), SweepError> {
    for branch in child
        .branches()
        .iter()
        .map(Some)
        .chain(std::iter::once(None).filter(|_| child.branches().is_empty()))
    {
        let expected_scope = enumeration::expected_scope_for_row(
            context,
            child,
            &row.row,
            branch,
            row.discovery_digest,
        )?;
        let work = enumeration::child_for_row(
            context,
            child,
            &row.row,
            branch,
            row.discovery,
            row.discovery_digest,
            budget,
        )?;
        if expected_scope.as_ref() != work.as_ref().map(WorkSpec::scope) {
            return Err(SweepError::Operation("independent child expectation differs from emitted child"));
        }
        if let Some(scope) = expected_scope {
            expected.push(scope);
        }
        if let Some(work) = work {
            push(children, work)?;
        }
    }
    Ok(())
}

fn append_tags(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    budget: &mut PageContextBudget,
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) -> Result<(), SweepError> {
    let Some(observation) = row.observation else {
        return Ok(());
    };
    let target_stage = target_stage(child, row.row.scope.branch());
    for branch in child
        .branches()
        .iter()
        .filter(|branch| target_stage.is_none_or(|source| branch.discriminator.as_str() == source))
        .map(Some)
        .chain(child.branches().is_empty().then_some(None))
    {
        append_tag_branch(context, child, row, observation, branch, budget, children, expected)?;
    }
    Ok(())
}

fn target_stage<'a>(child: &CallablePlan<'_>, source: Option<&'a str>) -> Option<&'a str> {
    source.filter(|source| {
        child
            .branches()
            .iter()
            .any(|target| target.discriminator.as_str() == *source)
    })
}

fn append_tag_branch(
    context: &Context<'_, '_>,
    child: &CallablePlan<'_>,
    row: &BoundRow<'_>,
    observation: &ResourceKey,
    branch: Option<&ExecutionBranch>,
    budget: &mut PageContextBudget,
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) -> Result<(), SweepError> {
    if !selected_tag_row(context, child, row, branch)? {
        return Ok(());
    }
    let tag_context = tag_context(context, child, row, branch);
    if let Some(work) =
        super::super::tag_endpoint::child_work(&tag_context, row.row.row, observation, budget)?
    {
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
