#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{NeighborhoodDecision, ScopeState};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn bounded_lookup_matches(
        requested_start: usize,
        requested_end: usize,
        length: usize,
        result_start: usize,
        result_end: usize,
    ) -> bool {
        result_start <= result_end
            && result_end <= length
            && if requested_start <= requested_end && requested_end <= length {
                result_start == requested_start && result_end == requested_end
            } else {
                result_start == 0 && result_end == 0
            }
    }

    pub open spec fn scope_state_matches(
        expected_count: usize,
        actual_count: usize,
        all_complete: bool,
        linked: bool,
        authority_complete: bool,
        state: ScopeState,
    ) -> bool {
        let empty = expected_count == 0 && actual_count == 0;
        let complete = expected_count == actual_count
            && all_complete
            && linked
            && authority_complete;
        match state {
            ScopeState::Complete => complete,
            ScopeState::Incomplete => !empty && !complete,
            ScopeState::Missing => empty && !complete,
        }
    }

    pub open spec fn neighborhood_decision_matches(
        forward_count: usize,
        reverse_count: usize,
        scope_complete: bool,
        references_complete: bool,
        decision: NeighborhoodDecision,
    ) -> bool {
        let has_references = forward_count > 0 || reverse_count > 0;
        match decision {
            NeighborhoodDecision::ReferenceClaimsObserved => has_references,
            NeighborhoodDecision::Isolated => {
                !has_references && scope_complete && references_complete
            },
            NeighborhoodDecision::Indeterminate => {
                !has_references && !(scope_complete && references_complete)
            },
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(start: usize, end: usize, length: usize) -> (
    usize[if start <= end && end <= length { start } else { 0 }],
    usize[if start <= end && end <= length { end } else { 0 }],
)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(range => ensures
    bounded_lookup_matches(start, end, length, range.0, range.1),
))]
pub(super) fn bounded_lookup_range(start: usize, end: usize, length: usize) -> (usize, usize) {
    if start <= end && end <= length {
        (start, end)
    } else {
        (0, 0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: usize, limit: usize) -> bool[count <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count <= limit),
))]
pub(super) fn forward_count_admitted(count: usize, limit: usize) -> bool {
    count <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(has_resolved_target: bool, candidate_count: usize) -> usize[
    if has_resolved_target { 1 } else { candidate_count }
]))]
#[cfg_attr(inventory_verus, verus_spec(count => ensures
    count == (if has_resolved_target { 1 } else { candidate_count }),
))]
pub(super) fn reverse_target_count(has_resolved_target: bool, candidate_count: usize) -> usize {
    if has_resolved_target {
        1
    } else {
        candidate_count
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: usize, limit: usize) -> bool[count <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count <= limit),
))]
pub(super) fn reverse_count_admitted(count: usize, limit: usize) -> bool {
    count <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(forward_count: usize, reverse_count: usize, forward_limit: usize, reverse_limit: usize) -> bool[
    forward_count <= forward_limit && reverse_count <= reverse_limit
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (forward_count <= forward_limit && reverse_count <= reverse_limit),
))]
pub(super) fn index_counts_admitted(
    forward_count: usize,
    reverse_count: usize,
    forward_limit: usize,
    reverse_limit: usize,
) -> bool {
    forward_count_admitted(forward_count, forward_limit)
        && reverse_count_admitted(reverse_count, reverse_limit)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(expected_count: usize, actual_count: usize) -> bool[
    expected_count == 0 && actual_count == 0
]))]
#[cfg_attr(inventory_verus, verus_spec(empty => ensures
    empty == (expected_count == 0 && actual_count == 0),
))]
pub(super) fn scope_counts_empty(expected_count: usize, actual_count: usize) -> bool {
    expected_count == 0 && actual_count == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(expected_count: usize, actual_count: usize, all_complete: bool, linked: bool) -> bool[
    expected_count == actual_count && all_complete && linked
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (expected_count == actual_count && all_complete && linked),
))]
pub(super) fn scope_complete_admitted(
    expected_count: usize,
    actual_count: usize,
    all_complete: bool,
    linked: bool,
) -> bool {
    expected_count == actual_count && all_complete && linked
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    expected_count: usize,
    actual_count: usize,
    all_complete: bool,
    linked: bool,
    authority_complete: bool,
) -> ScopeState[
    if expected_count == actual_count && all_complete && linked && authority_complete { 0 }
    else if expected_count == 0 && actual_count == 0 { 2 }
    else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    scope_state_matches(
        expected_count,
        actual_count,
        all_complete,
        linked,
        authority_complete,
        state,
    ),
))]
pub(super) fn scope_state_decision(
    expected_count: usize,
    actual_count: usize,
    all_complete: bool,
    linked: bool,
    authority_complete: bool,
) -> ScopeState {
    if scope_complete_admitted(
        expected_count,
        actual_count,
        all_complete,
        linked && authority_complete,
    ) {
        ScopeState::Complete
    } else if scope_counts_empty(expected_count, actual_count) {
        ScopeState::Missing
    } else {
        ScopeState::Incomplete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(indexed: bool, target_matches: bool) -> bool[
    indexed && target_matches
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (indexed && target_matches),
))]
pub(super) fn scope_reference_admitted(indexed: bool, target_matches: bool) -> bool {
    indexed && target_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(indexed: bool, target_matches: bool) -> bool[
    indexed && target_matches
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (indexed && target_matches),
))]
pub(super) fn indexed_scope_admitted(indexed: bool, target_matches: bool) -> bool {
    indexed && target_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(member_in_range: bool, member_in_scope: bool) -> bool[
    member_in_range && member_in_scope
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (member_in_range && member_in_scope),
))]
pub(super) fn scope_authority_member_admitted(
    member_in_range: bool,
    member_in_scope: bool,
) -> bool {
    member_in_range && member_in_scope
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    outcome_complete: bool,
    members_unique: bool,
    selected_prefix_count: usize,
    generation: u64,
    authority_generation: u64,
    observed_sweep_count: usize,
    latest_authoritative: bool,
) -> bool[
    outcome_complete && members_unique && selected_prefix_count > 0
        && generation > 0 && authority_generation == generation
        && observed_sweep_count > 0 && latest_authoritative
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (outcome_complete && members_unique && selected_prefix_count > 0
        && generation > 0 && authority_generation == generation
        && observed_sweep_count > 0 && latest_authoritative),
))]
pub(super) fn scope_authority_admitted(
    outcome_complete: bool,
    members_unique: bool,
    selected_prefix_count: usize,
    generation: u64,
    authority_generation: u64,
    observed_sweep_count: usize,
    latest_authoritative: bool,
) -> bool {
    outcome_complete
        && members_unique
        && selected_prefix_count > 0
        && generation > 0
        && authority_generation == generation
        && observed_sweep_count > 0
        && latest_authoritative
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    forward_count: usize,
    reverse_count: usize,
    scope_complete: bool,
    references_complete: bool,
) -> bool[
    forward_count == 0 && reverse_count == 0 && scope_complete && references_complete
]))]
#[cfg_attr(inventory_verus, verus_spec(isolated => ensures
    isolated == (forward_count == 0 && reverse_count == 0 && scope_complete && references_complete),
))]
pub(super) fn isolation_admitted(
    forward_count: usize,
    reverse_count: usize,
    scope_complete: bool,
    references_complete: bool,
) -> bool {
    forward_count == 0 && reverse_count == 0 && scope_complete && references_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn(forward_count: usize, reverse_count: usize, scope_complete: bool, references_complete: bool) ->
        NeighborhoodDecision[if forward_count > 0 || reverse_count > 0 { 0 } else if scope_complete && references_complete { 1 } else { 2 }]
))]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    neighborhood_decision_matches(
        forward_count,
        reverse_count,
        scope_complete,
        references_complete,
        decision,
    ),
))]
pub(super) fn neighborhood_decision(
    forward_count: usize,
    reverse_count: usize,
    scope_complete: bool,
    references_complete: bool,
) -> NeighborhoodDecision {
    if forward_count > 0 || reverse_count > 0 {
        NeighborhoodDecision::ReferenceClaimsObserved
    } else if isolation_admitted(
        forward_count,
        reverse_count,
        scope_complete,
        references_complete,
    ) {
        NeighborhoodDecision::Isolated
    } else {
        NeighborhoodDecision::Indeterminate
    }
}
