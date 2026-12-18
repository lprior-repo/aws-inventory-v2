mod decision;
#[cfg(kani)]
mod proofs;

use super::s04::TagHistory;
use decision::EvidenceSelection;
use inventory_core::inventory::{TagCoverage, TagObservation, TagSource};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TagReconcileError {
    #[error("embedded tag history is not inline evidence")]
    InvalidListingSource,
    #[error("dedicated tag history is not dedicated evidence")]
    InvalidDedicatedSource,
    #[error("tag histories identify different resources")]
    ResourceMismatch,
    #[error("selected tag history cannot produce an inventory observation")]
    InvalidHistory,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagReconciliation<T = TagObservation> {
    Published(T),
    Preserved(T),
    Denied(T),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum TagProvenance {
    Listing,
    Dedicated,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct ProvenancedObservation<T> {
    observation: T,
    provenance: TagProvenance,
    coverage: TagCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == TagProvenance::Listing) == (source == TagSource::Inline),
    (result == TagProvenance::Dedicated) == (source == TagSource::Dedicated),
))]
fn provenance(source: TagSource) -> TagProvenance {
    match source {
        TagSource::Inline => TagProvenance::Listing,
        TagSource::Dedicated => TagProvenance::Dedicated,
    }
}

pub fn reconcile_tags(
    listing: &TagHistory<'_>,
    dedicated: Option<&TagHistory<'_>>,
) -> Result<TagReconciliation, TagReconcileError> {
    let has_dedicated = dedicated.is_some();
    let dedicated_source = dedicated.is_some_and(|history| history.source() == TagSource::Dedicated);
    let listing_inline = listing.source() == TagSource::Inline;
    let dedicated_observed_at_ms =
        dedicated.map_or(listing.observed_at_ms(), |history| history.observed_at_ms());
    let selection = decision::select_evidence(
        listing_inline,
        has_dedicated,
        dedicated_source,
        listing.observed_at_ms(),
        dedicated_observed_at_ms,
    );
    let selected = match selection {
        EvidenceSelection::RejectListingSource => {
            return Err(TagReconcileError::InvalidListingSource);
        }
        EvidenceSelection::RejectDedicatedSource => {
            return Err(TagReconcileError::InvalidDedicatedSource);
        }
        EvidenceSelection::Listing => listing,
        EvidenceSelection::Dedicated => {
            let Some(dedicated) = dedicated else {
                return Err(TagReconcileError::InvalidDedicatedSource);
            };
            dedicated
        }
    };
    if dedicated.is_some_and(|history| listing.resource() != history.resource()) {
        return Err(TagReconcileError::ResourceMismatch);
    }
    let observation = selected
        .observation()
        .map_err(|_| TagReconcileError::InvalidHistory)?;
    let selected_coverage = observation.coverage();
    let selected_observation = ProvenancedObservation {
        observation,
        provenance: provenance(selected.source()),
        coverage: selected_coverage,
    };
    let previous = if selected_coverage == TagCoverage::Partial {
        listing.observation().ok().map(|observation| ProvenancedObservation {
            coverage: observation.coverage(),
            observation,
            provenance: provenance(listing.source()),
        })
    } else {
        None
    };
    Ok(decision::reconcile_observation(
        selected_observation,
        selected_coverage,
        previous,
    ))
}
