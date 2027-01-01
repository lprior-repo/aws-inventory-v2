#[cfg(test)]
use super::Rows;
use super::{
    CallablePlan, DiscoveryContext, DiscoveryFrame, OperationId, PageContextBudget, Record,
    RecordRead, ScopeKey, ServiceId, SweepError,
};

type PageSources<'a> = (&'a Record, &'a Record, &'a DiscoveryContext, &'a ScopeKey);

#[cfg(test)]
pub(in crate::execution::page) fn contexts(
    plan: &CallablePlan<'_>,
    rows: &[Record],
    request: &Record,
    response: &Record,
    ancestry: &DiscoveryContext,
    scope: &ScopeKey,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let mut budget = PageContextBudget::new(ancestry, rows.len())?;
    contexts_from(
        plan,
        Rows {
            items: rows,
            offset: 0,
        },
        request,
        response,
        ancestry,
        scope,
        &mut budget,
    )
}

#[cfg(test)]
pub(in crate::execution::page) fn contexts_from(
    plan: &CallablePlan<'_>,
    rows: Rows<'_>,
    request: &Record,
    response: &Record,
    ancestry: &DiscoveryContext,
    scope: &ScopeKey,
    budget: &mut PageContextBudget,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let end = rows
        .offset
        .checked_add(rows.items.len())
        .ok_or(SweepError::Operation(
            "discovery item ordinal exceeds bound",
        ))?;
    contexts_at(
        plan,
        (rows.offset..end).zip(rows.items.iter()),
        request,
        response,
        ancestry,
        scope,
        budget,
    )
}

#[cfg(test)]
pub(in crate::execution::page) fn contexts_at<'row>(
    plan: &CallablePlan<'_>,
    rows: impl ExactSizeIterator<Item = (usize, &'row Record)>,
    request: &Record,
    response: &Record,
    ancestry: &DiscoveryContext,
    scope: &ScopeKey,
    budget: &mut PageContextBudget,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let mut projection = None;
    contexts_at_projected(
        plan,
        rows,
        (request, response, ancestry, scope),
        budget,
        &mut projection,
        true,
    )
}

pub(in crate::execution::page) fn contexts_at_projected<'row, R: RecordRead + 'row>(
    plan: &CallablePlan<'_>,
    rows: impl ExactSizeIterator<Item = (usize, &'row R)>,
    sources: PageSources<'_>,
    budget: &mut PageContextBudget,
    projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
    cache_shared: bool,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let (request, response, ancestry, scope) = sources;
    let source = (scope.service(), scope.operation(), scope.branch());
    let mut contexts = Vec::new();
    contexts.try_reserve(rows.len())?;
    for (ordinal, row) in rows {
        let frame = if !cache_shared {
            project_frame(plan, ordinal, row, request, response, source)?
        } else {
            let ordinal_u32 = u32::try_from(ordinal)
                .map_err(|_| SweepError::Operation("discovery item ordinal exceeds bound"))?;
            let frame = if let Some(cached) = projection.as_ref() {
                DiscoveryFrame::project_with(
                    (source.0.clone(), source.1.clone(), source.2),
                    ordinal_u32,
                    plan.context_projection(),
                    row,
                    cached,
                )
            } else {
                let (frame, cached) = DiscoveryFrame::project_first(
                    (source.0.clone(), source.1.clone(), source.2),
                    ordinal_u32,
                    plan.context_projection(),
                    row,
                    response,
                    request,
                )
                .map_err(|_| SweepError::Operation("reviewed discovery projection failed"))?;
                *projection = Some(cached);
                Ok(frame)
            };
            frame.map_err(|_| SweepError::Operation("reviewed discovery projection failed"))?
        };
        let (context, bytes) = ancestry
            .push_checked(frame)
            .map_err(|_| SweepError::Operation("discovery ancestry exceeds bounds"))?;
        budget.charge(bytes)?;
        contexts.push(context);
    }
    Ok(contexts)
}

pub(crate) fn project_frame(
    plan: &CallablePlan<'_>,
    ordinal: usize,
    row: &dyn RecordRead,
    request: &Record,
    response: &Record,
    source: (&ServiceId, &OperationId, Option<&str>),
) -> Result<DiscoveryFrame, SweepError> {
    let converted_ordinal = u32::try_from(ordinal)
        .map_err(|_| SweepError::Operation("discovery item ordinal exceeds bound"))?;
    DiscoveryFrame::project(
        source.0.clone(),
        source.1.clone(),
        converted_ordinal,
        plan.context_projection(),
        row,
        response,
        request,
    )
    .and_then(|frame| frame.with_branch(source.2))
    .map_err(|_| SweepError::Operation("reviewed discovery projection failed"))
}
