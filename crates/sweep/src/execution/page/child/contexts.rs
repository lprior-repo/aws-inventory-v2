#[cfg(test)]
use super::Rows;
use super::{
    CallablePlan, DiscoveryContext, DiscoveryFrame, DiscoveryFrameIdentity, OperationId,
    PageContextBudget, Record, RecordRead, ScopeKey, ServiceId, SweepError,
};

#[derive(Clone, Copy)]
pub(in crate::execution::page) struct PageSources<'a, 'catalog> {
    plan: &'a CallablePlan<'catalog>,
    request: &'a Record,
    response: &'a Record,
    ancestry: &'a DiscoveryContext,
    scope: &'a ScopeKey,
}

impl<'a, 'catalog> PageSources<'a, 'catalog> {
    pub(in crate::execution::page) fn new(
        plan: &'a CallablePlan<'catalog>,
        request: &'a Record,
        response: &'a Record,
        ancestry: &'a DiscoveryContext,
        scope: &'a ScopeKey,
    ) -> Self {
        Self {
            plan,
            request,
            response,
            ancestry,
            scope,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FrameSources<'a, 'catalog> {
    plan: &'a CallablePlan<'catalog>,
    request: &'a Record,
    response: &'a Record,
    source: (&'a ServiceId, &'a OperationId, Option<&'a str>),
}

impl<'a, 'catalog> FrameSources<'a, 'catalog> {
    pub(crate) fn new(
        plan: &'a CallablePlan<'catalog>,
        request: &'a Record,
        response: &'a Record,
        source: (&'a ServiceId, &'a OperationId, Option<&'a str>),
    ) -> Self {
        Self {
            plan,
            request,
            response,
            source,
        }
    }
}

#[cfg(test)]
pub(in crate::execution::page) fn contexts(
    rows: &[Record],
    sources: &PageSources<'_, '_>,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let mut budget = PageContextBudget::new(sources.ancestry, rows.len())?;
    contexts_from(
        Rows {
            items: rows,
            offset: 0,
        },
        sources,
        &mut budget,
    )
}

#[cfg(test)]
pub(in crate::execution::page) fn contexts_from(
    rows: Rows<'_>,
    sources: &PageSources<'_, '_>,
    budget: &mut PageContextBudget,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let end = rows
        .offset
        .checked_add(rows.items.len())
        .ok_or(SweepError::Operation(
            "discovery item ordinal exceeds bound",
        ))?;
    contexts_at((rows.offset..end).zip(rows.items.iter()), sources, budget)
}

#[cfg(test)]
pub(in crate::execution::page) fn contexts_at<'row>(
    rows: impl ExactSizeIterator<Item = (usize, &'row Record)>,
    sources: &PageSources<'_, '_>,
    budget: &mut PageContextBudget,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let mut projection = None;
    contexts_at_projected(rows, sources, budget, &mut projection, true)
}

pub(in crate::execution::page) fn contexts_at_projected<'row, R: RecordRead + 'row>(
    rows: impl ExactSizeIterator<Item = (usize, &'row R)>,
    sources: &PageSources<'_, '_>,
    budget: &mut PageContextBudget,
    projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
    cache_shared: bool,
) -> Result<Vec<DiscoveryContext>, SweepError> {
    let PageSources {
        plan,
        request,
        response,
        ancestry,
        scope,
    } = *sources;
    let source = (scope.service(), scope.operation(), scope.branch());
    let frame_sources = FrameSources {
        plan,
        request,
        response,
        source,
    };
    let inputs = FrameInputs {
        sources: frame_sources,
        scope,
    };
    let mut contexts = Vec::new();
    contexts.try_reserve(rows.len())?;
    for (ordinal, row) in rows {
        let frame = inputs.frame(row, projection, cache_shared, ordinal)?;
        let (context, bytes) = ancestry
            .push_checked(frame)
            .map_err(|_| SweepError::Operation("discovery ancestry exceeds bounds"))?;
        budget.charge(bytes)?;
        contexts.push(context);
    }
    Ok(contexts)
}

struct FrameInputs<'a, 'catalog> {
    sources: FrameSources<'a, 'catalog>,
    scope: &'a ScopeKey,
}

impl FrameInputs<'_, '_> {
    fn identity(&self, ordinal: usize) -> Result<DiscoveryFrameIdentity<'_>, SweepError> {
        Ok(DiscoveryFrameIdentity {
            service: self.scope.service().clone(),
            operation: self.scope.operation().clone(),
            ordinal: u32::try_from(ordinal)
                .map_err(|_| SweepError::Operation("discovery item ordinal exceeds bound"))?,
            branch: self.scope.branch(),
        })
    }

    fn frame<R: RecordRead>(
        &self,
        row: &R,
        projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
        cache_shared: bool,
        ordinal: usize,
    ) -> Result<DiscoveryFrame, SweepError> {
        if !cache_shared {
            return project_frame(ordinal, row, &self.sources);
        }
        if let Some(cached) = projection.as_ref() {
            return DiscoveryFrame::project_with(
                &self.identity(ordinal)?,
                self.sources.plan.context_projection(),
                row,
                cached,
            )
            .map_err(|_| SweepError::Operation("reviewed discovery projection failed"));
        }
        let (frame, cached) = DiscoveryFrame::project_first(
            &self.identity(ordinal)?,
            self.sources.plan.context_projection(),
            row,
            self.sources.response,
            self.sources.request,
        )
        .map_err(|_| SweepError::Operation("reviewed discovery projection failed"))?;
        *projection = Some(cached);
        Ok(frame)
    }
}

pub(crate) fn project_frame(
    ordinal: usize,
    row: &dyn RecordRead,
    sources: &FrameSources<'_, '_>,
) -> Result<DiscoveryFrame, SweepError> {
    let identity = DiscoveryFrameIdentity {
        service: sources.source.0.clone(),
        operation: sources.source.1.clone(),
        ordinal: u32::try_from(ordinal)
            .map_err(|_| SweepError::Operation("discovery item ordinal exceeds bound"))?,
        branch: sources.source.2,
    };
    DiscoveryFrame::project(
        &identity,
        sources.plan.context_projection(),
        row,
        sources.response,
        sources.request,
    )
    .map_err(|_| SweepError::Operation("reviewed discovery projection failed"))
}
