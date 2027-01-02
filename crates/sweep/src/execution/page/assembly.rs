mod chunk;
mod page;
mod selection;

use super::{
    PageParts, PageRequest, WorkLease, call, child, consumer_index::ConsumerIndex, cursor,
    resource_emissions, rows, tag_endpoint,
};
use crate::{SweepError, record, resource_projection};
use inventory_core::{
    catalog::runtime::{CallablePlan, Emission, PlanPurpose, RuntimeCatalog},
    inventory::{AccountId, DiscoveryContext, RegionId, TagObservation},
};

pub(super) const ROWS_PER_CHECKPOINT: usize = 32;
pub(super) const MAX_PAGE_ROWS: usize = 100_000;
pub(super) const MAX_PAGE_REFERENCES: usize = 10_000;
pub(super) const MAX_PAGE_CHILDREN: usize = 10_000;
const MAX_PAGE_TAG_PAIRS: usize = 50_000;

pub(super) struct Context<'a, 'catalog> {
    pub catalog: &'a RuntimeCatalog<'catalog>,
    pub account: &'a AccountId,
    pub home: &'a RegionId,
    pub executor: &'a inventory_engine::limiter::ApiExecutor,
    pub consumers: &'a ConsumerIndex<'a, 'catalog>,
    pub max_pages: u32,
}

pub(super) fn checkpoint(
    executor: &inventory_engine::limiter::ApiExecutor,
) -> Result<(), SweepError> {
    if executor.is_cancelled() {
        return Err(inventory_engine::limiter::ApiError::Cancelled.into());
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct YieldBudget {
    rows: usize,
}

pub(super) async fn yield_after_rows(budget: &mut YieldBudget, rows: usize) {
    budget.rows = budget.rows.saturating_add(rows);
    if budget.rows >= ROWS_PER_CHECKPOINT {
        budget.rows %= ROWS_PER_CHECKPOINT;
        tokio::task::yield_now().await;
    }
}

pub(crate) struct PageSource<'a, 'catalog> {
    pub(crate) context: &'a Context<'a, 'catalog>,
    pub(crate) lease: &'a WorkLease,
    pub(crate) plan: &'a CallablePlan<'catalog>,
    pub(crate) request: &'a PageRequest,
    pub(crate) ancestry: &'a DiscoveryContext,
}

pub(super) async fn prepare(
    source: PageSource<'_, '_>,
    cursor: cursor::Cursor,
    response: call::DecodedResponse,
) -> Result<PageParts, SweepError> {
    checkpoint(source.context.executor)?;
    page::Page::new(source, response)?.prepare(cursor).await
}

pub(super) fn append(
    parts: &mut PageParts,
    next: PageParts,
    tag_pairs: &mut usize,
) -> Result<(), SweepError> {
    let pairs = tag_pairs_after(*tag_pairs, &next.tags)?;
    check_length(
        parts.references.len(),
        next.references.len(),
        MAX_PAGE_REFERENCES,
        "page exceeds the atomic reference bound",
    )?;
    check_length(
        parts.children.len(),
        next.children.len(),
        MAX_PAGE_CHILDREN,
        "page exceeds the atomic child-work bound",
    )?;
    append_rows(parts, next)?;
    *tag_pairs = pairs;
    Ok(())
}

fn tag_pairs_after(count: usize, tags: &[TagObservation]) -> Result<usize, SweepError> {
    tags.iter().try_fold(count, |item_count, tag| {
        item_count
            .checked_add(tag.tags().len())
            .filter(|tag_count| *tag_count <= MAX_PAGE_TAG_PAIRS)
            .ok_or(SweepError::Operation(
                "page exceeds the atomic tag pair bound",
            ))
    })
}

fn check_length(
    current: usize,
    next: usize,
    maximum: usize,
    message: &'static str,
) -> Result<(), SweepError> {
    if current.checked_add(next).is_none_or(|len| len > maximum) {
        return Err(SweepError::Operation(message));
    }
    Ok(())
}

fn append_rows(parts: &mut PageParts, next: PageParts) -> Result<(), SweepError> {
    merge(&mut parts.observations, next.observations)?;
    merge(&mut parts.references, next.references)?;
    merge(&mut parts.tags, next.tags)?;
    merge(&mut parts.children, next.children)?;
    merge(&mut parts.expected_children, next.expected_children)?;
    parts.skipped_child_requests = parts
        .skipped_child_requests
        .saturating_add(next.skipped_child_requests);
    Ok(())
}

fn merge<T>(target: &mut Vec<T>, source: Vec<T>) -> Result<(), SweepError> {
    if target.is_empty() {
        *target = source;
    } else if !source.is_empty() {
        target.try_reserve(source.len())?;
        target.extend(source);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod cooperative_tests;

#[cfg(test)]
mod emit_scope_members;
#[cfg(test)]
mod stage_tests;

#[cfg(test)]
mod row_assertion_tests;

#[cfg(test)]
mod region_tests;
