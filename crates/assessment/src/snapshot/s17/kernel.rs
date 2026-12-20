#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvidenceSelection {
    Listing,
    Dedicated,
    RejectListingSource,
    RejectDedicatedSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvidenceDecision {
    Publish,
    Deny,
    Preserve,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TagReconciliation<T> {
    Published(T),
    Denied(T),
    Preserved(T),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@),))]
fn bytes_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len().saturating_sub(index),
    ))]
    while index < left.len() {
        let (Some(left_byte), Some(right_byte)) = (left.get(index), right.get(index)) else {
            return false;
        };
        if *left_byte != *right_byte {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match observed_sweep {
        Some(observed) => page_sweep@ == snapshot_sweep@ && observed@ == snapshot_sweep@,
        None => page_sweep@ == snapshot_sweep@,
    }
))]
pub(crate) fn sweep_context_matches(
    snapshot_sweep: &[u8],
    page_sweep: &[u8],
    observed_sweep: Option<&[u8]>,
) -> bool {
    match observed_sweep {
        Some(observed) => {
            bytes_equal(page_sweep, snapshot_sweep) && bytes_equal(observed, snapshot_sweep)
        }
        None => bytes_equal(page_sweep, snapshot_sweep),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (listing_inline
        && dedicated_is_dedicated
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms))
))]
pub(crate) fn dedicated_supersedes_in_sweep(
    listing_inline: bool,
    dedicated_is_dedicated: bool,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> bool {
    listing_inline
        && dedicated_is_dedicated
        && (same_sweep || dedicated_observed_at_ms > listing_observed_at_ms)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !listing_inline {
        EvidenceSelection::RejectListingSource
    } else {
        match dedicated_is_dedicated {
            None => EvidenceSelection::Listing,
            Some(false) => EvidenceSelection::RejectDedicatedSource,
            Some(true) => {
                if same_sweep || dedicated_observed_at_ms > listing_observed_at_ms {
                    EvidenceSelection::Dedicated
                } else {
                    EvidenceSelection::Listing
                }
            }
        }
    }
))]
pub(crate) fn select_evidence_in_sweep(
    listing_inline: bool,
    dedicated_is_dedicated: Option<bool>,
    same_sweep: bool,
    listing_observed_at_ms: i64,
    dedicated_observed_at_ms: i64,
) -> EvidenceSelection {
    if !listing_inline {
        return EvidenceSelection::RejectListingSource;
    }
    match dedicated_is_dedicated {
        None => EvidenceSelection::Listing,
        Some(true) => {
            if dedicated_supersedes_in_sweep(
                listing_inline,
                true,
                same_sweep,
                listing_observed_at_ms,
                dedicated_observed_at_ms,
            ) {
                EvidenceSelection::Dedicated
            } else {
                EvidenceSelection::Listing
            }
        }
        Some(false) => EvidenceSelection::RejectDedicatedSource,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (selected_complete, selected_partial) {
        (true, false) => EvidenceDecision::Publish,
        (false, true) => EvidenceDecision::Preserve,
        _ => EvidenceDecision::Deny,
    }
))]
pub(crate) fn evidence_decision(
    selected_complete: bool,
    selected_partial: bool,
) -> EvidenceDecision {
    match (selected_complete, selected_partial) {
        (true, false) => EvidenceDecision::Publish,
        (false, true) => EvidenceDecision::Preserve,
        _ => EvidenceDecision::Deny,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (selected_complete, selected_partial) {
        (true, false) => match result {
            TagReconciliation::Published(value) => value == selected,
            _ => false,
        },
        (false, true) => match previous {
            Some(previous_observation) =>
                if previous_inline && previous_complete {
                    match result {
                        TagReconciliation::Preserved(value) => value == previous_observation,
                        _ => false,
                    }
                } else {
                    match result {
                        TagReconciliation::Denied(value) => value == selected,
                        _ => false,
                    }
                },
            None => match result {
                TagReconciliation::Denied(value) => value == selected,
                _ => false,
            },
        },
        _ => match result {
            TagReconciliation::Denied(value) => value == selected,
            _ => false,
        },
    }
))]
pub(crate) fn reconcile_observation<T>(
    selected: T,
    selected_complete: bool,
    selected_partial: bool,
    previous: Option<T>,
    previous_inline: bool,
    previous_complete: bool,
) -> TagReconciliation<T> {
    match evidence_decision(selected_complete, selected_partial) {
        EvidenceDecision::Publish => TagReconciliation::Published(selected),
        EvidenceDecision::Deny => TagReconciliation::Denied(selected),
        EvidenceDecision::Preserve => match previous {
            Some(previous_observation) if previous_inline && previous_complete => {
                TagReconciliation::Preserved(previous_observation)
            }
            _ => TagReconciliation::Denied(selected),
        },
    }
}
