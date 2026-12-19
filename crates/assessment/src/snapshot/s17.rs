mod decision;

use super::s02::SweepSnapshot;
use super::s04::{TagHistory, TagPair};
use decision::{EvidenceCoverage, EvidenceSelection, ProvenancedObservation, Source};
use inventory_core::inventory::{ResourceId, TagCoverage, TagObservation, TagSource};
use inventory_engine::inventory::{CommitResult, InventoryStore, PageCommit, StoreError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TagReconcileError {
    #[error("embedded tag history is not inline evidence")]
    InvalidListingSource,
    #[error("dedicated tag history is not dedicated evidence")]
    InvalidDedicatedSource,
    #[error("tag histories identify different resources")]
    ResourceMismatch,
    #[error("tag history does not belong to the supplied snapshot sweep")]
    SweepContextMismatch,
    #[error("tag history or page scope is outside snapshot coverage")]
    ScopeContextMismatch,
    #[error("selected tag history cannot produce an inventory observation")]
    InvalidHistory,
}

#[derive(Debug, thiserror::Error)]
pub enum PageTagCommitError {
    #[error(transparent)]
    Reconciliation(#[from] TagReconcileError),
    #[error(transparent)]
    Store(#[from] StoreError),
}
pub type TagReconciliation = decision::TagReconciliation<TagObservation>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonicalTagHistory<'history, 'tags> {
    Published(&'history TagHistory<'tags>),
    Preserved {
        selected: &'history TagHistory<'tags>,
        previous: &'history TagHistory<'tags>,
    },
    Denied(&'history TagHistory<'tags>),
}

impl<'history, 'tags> CanonicalTagHistory<'history, 'tags> {
    pub fn selected_history(&self) -> &'history TagHistory<'tags> {
        match self {
            Self::Published(history) | Self::Denied(history) => history,
            Self::Preserved { selected, .. } => selected,
        }
    }
}

pub fn reconcile_snapshot_history<'history, 'tags>(
    listing: &'history TagHistory<'tags>,
    listing_sweep: &ResourceId,
    dedicated: Option<(&'history TagHistory<'tags>, &ResourceId)>,
) -> Result<CanonicalTagHistory<'history, 'tags>, TagReconcileError> {
    if listing.source() != TagSource::Inline {
        return Err(TagReconcileError::InvalidListingSource);
    }
    if dedicated.is_some_and(|(history, _)| history.source() != TagSource::Dedicated) {
        return Err(TagReconcileError::InvalidDedicatedSource);
    }
    if dedicated.is_some_and(|(history, _)| history.resource() != listing.resource()) {
        return Err(TagReconcileError::ResourceMismatch);
    }
    let same_sweep = dedicated.is_some_and(|(_, sweep)| sweep == listing_sweep);
    let dedicated_at_ms = dedicated.map_or(listing.observed_at_ms(), |(history, _)| {
        history.observed_at_ms()
    });
    let selection = decision::select_evidence_in_sweep(
        true,
        dedicated.is_some(),
        dedicated.is_some(),
        same_sweep,
        listing.observed_at_ms(),
        dedicated_at_ms,
    );
    let selected = match selection {
        EvidenceSelection::Listing => listing,
        EvidenceSelection::Dedicated => dedicated
            .map(|(history, _)| history)
            .ok_or(TagReconcileError::InvalidDedicatedSource)?,
        EvidenceSelection::RejectListingSource => {
            return Err(TagReconcileError::InvalidListingSource);
        }
        EvidenceSelection::RejectDedicatedSource => {
            return Err(TagReconcileError::InvalidDedicatedSource);
        }
    };
    let coverage = decision_coverage(selected.coverage());
    let selected_evidence = ProvenancedObservation {
        observation: selected,
        provenance: decision::provenance(decision_source(selected.source())),
        coverage,
    };
    let previous = (coverage == EvidenceCoverage::Partial).then_some(ProvenancedObservation {
        observation: listing,
        provenance: decision::provenance(Source::Listing),
        coverage: decision_coverage(listing.coverage()),
    });
    let result = match decision::reconcile_observation(selected_evidence, coverage, previous) {
        decision::TagReconciliation::Published(_) => CanonicalTagHistory::Published(selected),
        decision::TagReconciliation::Preserved(_) => CanonicalTagHistory::Preserved {
            selected,
            previous: listing,
        },
        decision::TagReconciliation::Denied(_) => CanonicalTagHistory::Denied(selected),
    };
    Ok(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepTagHistory<'a> {
    history: TagHistory<'a>,
    sweep: Arc<SweepSnapshot>,
}

impl<'a> SweepTagHistory<'a> {
    pub(super) fn new(history: TagHistory<'a>, sweep: Arc<SweepSnapshot>) -> Self {
        Self { history, sweep }
    }

    pub fn history(&self) -> &TagHistory<'a> {
        &self.history
    }

    pub fn sweep_id(&self) -> &ResourceId {
        self.sweep.identity().sweep_id()
    }

    pub(super) fn sweep(&self) -> &SweepSnapshot {
        &self.sweep
    }
}

pub struct ReconciledPageCommit<'h> {
    page: PageCommit,
    evidence: Vec<SweepTagHistory<'h>>,
}

impl<'h> ReconciledPageCommit<'h> {
    pub(super) fn new(page: PageCommit, evidence: Vec<SweepTagHistory<'h>>) -> Self {
        Self { page, evidence }
    }
    pub async fn commit<S: InventoryStore>(
        mut self,
        store: &S,
    ) -> Result<CommitResult, PageTagCommitError> {
        prepare_page_tags(&mut self.page, &self.evidence)?;
        Ok(store.commit_page(self.page).await?)
    }
}

fn prepare_page_tags(
    page: &mut PageCommit,
    evidence: &[SweepTagHistory<'_>],
) -> Result<(), TagReconcileError> {
    let sweep_id = page.lease.sweep().as_str();
    page.tags.sort_unstable_by(|left, right| {
        left.resource()
            .cmp(right.resource())
            .then_with(|| source_order(left.source()).cmp(&source_order(right.source())))
    });
    let mut reconciled = Vec::with_capacity(page.tags.len());
    let mut start = 0;
    while let Some(first) = page.tags.get(start) {
        let mut end = start
            .checked_add(1)
            .ok_or(TagReconcileError::InvalidHistory)?;
        while page
            .tags
            .get(end)
            .is_some_and(|candidate| candidate.resource() == first.resource())
        {
            end = end
                .checked_add(1)
                .ok_or(TagReconcileError::InvalidHistory)?;
        }
        let group = page
            .tags
            .get(start..end)
            .ok_or(TagReconcileError::InvalidHistory)?;
        project_page_tag_group(page, sweep_id, group, evidence, &mut reconciled)?;
        start = end;
    }
    page.tags = reconciled;
    Ok(())
}

fn project_page_tag_group(
    page: &PageCommit,
    sweep_id: &str,
    group: &[TagObservation],
    evidence: &[SweepTagHistory<'_>],
    output: &mut Vec<TagObservation>,
) -> Result<(), TagReconcileError> {
    let (page_listing, page_detail) = split_page_observations(group)?;
    if group.is_empty() {
        return Err(TagReconcileError::InvalidHistory);
    }
    let listing = select_listing(page_listing, page.observed_at_ms, sweep_id);
    let Some(listing) = listing else {
        if group
            .iter()
            .any(|observation| observation.source() == TagSource::Dedicated)
        {
            return Err(TagReconcileError::InvalidListingSource);
        }
        output.extend(group.iter().cloned());
        return Ok(());
    };
    let detail = select_detail(
        page_detail,
        &listing,
        page.observed_at_ms,
        sweep_id,
        evidence,
    )?;
    match detail {
        Some(detail) => {
            let selected = reconcile_pair(&listing, &detail)?;
            let sweep_id = match selected.source() {
                TagSource::Inline => listing.sweep_id,
                TagSource::Dedicated => detail.sweep_id,
            };
            output.push(
                selected.with_observed_sweep(
                    inventory_core::inventory::ResourceId::parse(sweep_id)
                        .map_err(|_| TagReconcileError::InvalidHistory)?,
                ),
            );
        }
        None => output.push(
            listing
                .observation
                .with_observed_at_ms(listing.observed_at_ms)
                .map_err(|_| TagReconcileError::InvalidHistory)?
                .with_observed_sweep(
                    inventory_core::inventory::ResourceId::parse(listing.sweep_id)
                        .map_err(|_| TagReconcileError::InvalidHistory)?,
                ),
        ),
    }
    Ok(())
}

fn split_page_observations(
    group: &[TagObservation],
) -> Result<(Option<&TagObservation>, Option<&TagObservation>), TagReconcileError> {
    let mut listing = None;
    let mut dedicated = None;
    for observation in group {
        let slot = match observation.source() {
            TagSource::Inline => &mut listing,
            TagSource::Dedicated => &mut dedicated,
        };
        if slot.replace(observation).is_some() {
            return Err(TagReconcileError::InvalidHistory);
        }
    }
    Ok((listing, dedicated))
}

struct TagCandidate<'a> {
    observation: TagObservation,
    observed_at_ms: i64,
    sweep_id: &'a str,
}

fn select_listing<'a>(
    page_listing: Option<&TagObservation>,
    page_at_ms: i64,
    page_sweep: &'a str,
) -> Option<TagCandidate<'a>> {
    page_listing.map(|observation| TagCandidate {
        observation: observation.clone(),
        observed_at_ms: observation.observed_at_ms().unwrap_or(page_at_ms),
        sweep_id: page_sweep,
    })
}

fn choose_candidate<'a>(
    selected: Option<TagCandidate<'a>>,
    candidate: TagCandidate<'a>,
    page_sweep: &str,
) -> Result<Option<TagCandidate<'a>>, TagReconcileError> {
    let Some(current) = selected else {
        return Ok(Some(candidate));
    };
    match candidate.observed_at_ms.cmp(&current.observed_at_ms) {
        std::cmp::Ordering::Greater => Ok(Some(candidate)),
        std::cmp::Ordering::Less => Ok(Some(current)),
        std::cmp::Ordering::Equal => choose_equal_time(current, candidate, page_sweep),
    }
}

fn choose_equal_time<'a>(
    current: TagCandidate<'a>,
    candidate: TagCandidate<'a>,
    page_sweep: &str,
) -> Result<Option<TagCandidate<'a>>, TagReconcileError> {
    if current.sweep_id == candidate.sweep_id && current.observation == candidate.observation {
        return Ok(Some(current));
    }
    match (
        current.sweep_id == page_sweep,
        candidate.sweep_id == page_sweep,
    ) {
        (true, false) => Ok(Some(current)),
        (false, true) => Ok(Some(candidate)),
        _ => Err(TagReconcileError::InvalidHistory),
    }
}

fn select_detail<'a>(
    page_detail: Option<&TagObservation>,
    listing: &TagCandidate<'_>,
    page_at_ms: i64,
    page_sweep: &'a str,
    evidence: &'a [SweepTagHistory<'_>],
) -> Result<Option<TagCandidate<'a>>, TagReconcileError> {
    let mut selected = page_detail.map(|observation| TagCandidate {
        observation: observation.clone(),
        observed_at_ms: observation.observed_at_ms().unwrap_or(page_at_ms),
        sweep_id: page_sweep,
    });
    for history in evidence
        .iter()
        .filter(|candidate| candidate.history().resource() == listing.observation.resource())
    {
        if history.history().source() != TagSource::Dedicated {
            continue;
        }
        let candidate = TagCandidate {
            observation: history
                .history()
                .observation()
                .map_err(|_| TagReconcileError::InvalidHistory)?,
            observed_at_ms: history.history().observed_at_ms(),
            sweep_id: history.sweep_id().as_str(),
        };
        if !eligible(listing, &candidate) {
            continue;
        }
        if selected.as_ref().is_some_and(|current| {
            current.observed_at_ms == candidate.observed_at_ms
                && current.sweep_id == candidate.sweep_id
                && current.observation != candidate.observation
        }) {
            return Err(TagReconcileError::InvalidHistory);
        }
        selected = choose_candidate(selected, candidate, page_sweep)?;
    }
    if selected
        .as_ref()
        .is_some_and(|candidate| !eligible(listing, candidate))
    {
        return Ok(None);
    }
    Ok(selected)
}

fn eligible(listing: &TagCandidate<'_>, dedicated: &TagCandidate<'_>) -> bool {
    dedicated.observation.source() == TagSource::Dedicated
        && dedicated.observation.resource() == listing.observation.resource()
        && decision::dedicated_supersedes_in_sweep(
            true,
            true,
            true,
            listing.sweep_id == dedicated.sweep_id,
            listing.observed_at_ms,
            dedicated.observed_at_ms,
        )
}

fn reconcile_pair(
    listing: &TagCandidate<'_>,
    dedicated: &TagCandidate<'_>,
) -> Result<TagObservation, TagReconcileError> {
    let observation = match reconcile_histories(listing, dedicated)? {
        TagReconciliation::Published(observation)
        | TagReconciliation::Preserved(observation)
        | TagReconciliation::Denied(observation) => observation,
    };
    let (observed_at_ms, observed_sweep) = match observation.source() {
        TagSource::Inline => (listing.observed_at_ms, listing.sweep_id),
        TagSource::Dedicated => (dedicated.observed_at_ms, dedicated.sweep_id),
    };
    let observed_sweep =
        ResourceId::parse(observed_sweep).map_err(|_| TagReconcileError::InvalidHistory)?;
    Ok(observation
        .with_observed_at_ms(observed_at_ms)
        .map_err(|_| TagReconcileError::InvalidHistory)?
        .with_observed_sweep(observed_sweep))
}

fn reconcile_histories(
    listing: &TagCandidate<'_>,
    dedicated: &TagCandidate<'_>,
) -> Result<TagReconciliation, TagReconcileError> {
    let listing_history = tag_history(&listing.observation, listing.observed_at_ms)?;
    let dedicated_history = tag_history(&dedicated.observation, dedicated.observed_at_ms)?;
    let listing_sweep =
        ResourceId::parse(listing.sweep_id).map_err(|_| TagReconcileError::InvalidHistory)?;
    let dedicated_sweep =
        ResourceId::parse(dedicated.sweep_id).map_err(|_| TagReconcileError::InvalidHistory)?;
    let result = reconcile_snapshot_history(
        &listing_history,
        &listing_sweep,
        Some((&dedicated_history, &dedicated_sweep)),
    )?;
    history_reconciliation_observation(result)
}

fn tag_history<'a>(
    observation: &'a TagObservation,
    observed_at_ms: i64,
) -> Result<TagHistory<'a>, TagReconcileError> {
    let tags = observation
        .tags()
        .iter()
        .map(|tag| TagPair {
            key: tag.key(),
            value: tag.value(),
        })
        .collect();
    TagHistory::new(
        observation.resource().clone(),
        observation.coverage(),
        observation.source(),
        observed_at_ms,
        (observation.coverage() == TagCoverage::Complete).then_some(observed_at_ms),
        tags,
    )
    .map_err(|_| TagReconcileError::InvalidHistory)
}

fn source_order(source: TagSource) -> u8 {
    match source {
        TagSource::Inline => 0,
        TagSource::Dedicated => 1,
    }
}
fn decision_source(source: TagSource) -> Source {
    match source {
        TagSource::Inline => Source::Listing,
        TagSource::Dedicated => Source::Dedicated,
    }
}

fn decision_coverage(coverage: TagCoverage) -> EvidenceCoverage {
    match coverage {
        TagCoverage::Complete => EvidenceCoverage::Complete,
        TagCoverage::Partial => EvidenceCoverage::Partial,
        TagCoverage::Failed => EvidenceCoverage::Failed,
        TagCoverage::Unobserved => EvidenceCoverage::Unobserved,
    }
}

pub(super) fn history_reconciliation_observation(
    result: CanonicalTagHistory<'_, '_>,
) -> Result<TagReconciliation, TagReconcileError> {
    match result {
        CanonicalTagHistory::Published(history) => Ok(decision::TagReconciliation::Published(
            history
                .observation()
                .map_err(|_| TagReconcileError::InvalidHistory)?,
        )),
        CanonicalTagHistory::Preserved { previous, .. } => {
            Ok(decision::TagReconciliation::Preserved(
                previous
                    .observation()
                    .map_err(|_| TagReconcileError::InvalidHistory)?,
            ))
        }
        CanonicalTagHistory::Denied(history) => Ok(decision::TagReconciliation::Denied(
            history
                .observation()
                .map_err(|_| TagReconcileError::InvalidHistory)?,
        )),
    }
}
