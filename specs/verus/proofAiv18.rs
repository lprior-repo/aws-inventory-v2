#![forbid(unsafe_code)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/maps/html_path/decision.rs"]
mod selection;
#[path = "../../crates/assessment/src/maps/path/decision.rs"]
mod path;

verus! {

fn absent_source_never_reaches_path_search(target_present: bool) -> (query: bool)
    ensures query == false,
{
    match selection::classify_selection(false, target_present) {
        selection::SelectionDecision::MissingSource => false,
        selection::SelectionDecision::MissingTarget => false,
        selection::SelectionDecision::Ready => true,
    }
}

fn absent_target_never_reaches_path_search() -> (query: bool)
    ensures query == false,
{
    match selection::classify_selection(true, false) {
        selection::SelectionDecision::MissingSource => false,
        selection::SelectionDecision::MissingTarget => false,
        selection::SelectionDecision::Ready => true,
    }
}

fn connected_decision_requires_verified_contiguous_route_edges(
    source_present: bool,
    target_present: bool,
    paths: usize,
    unresolved: usize,
    complete: bool,
    edge_source_matches: bool,
    edge_target_matches: bool,
    edge_verified: bool,
) -> (explainable: bool)
    ensures explainable == (source_present && target_present && paths > 0
        && edge_source_matches && edge_target_matches && edge_verified),
{
    let selected = selection::classify_selection(source_present, target_present);
    let search = path::classify_search(paths, unresolved, complete);
    let edge = path::route_step_admitted(
        edge_source_matches,
        edge_target_matches,
        edge_verified,
    );
    let selected_ready = match selected {
        selection::SelectionDecision::Ready => true,
        selection::SelectionDecision::MissingSource => false,
        selection::SelectionDecision::MissingTarget => false,
    };
    let search_paths = match search {
        path::SearchDecision::Paths => true,
        path::SearchDecision::NoKnownPath => false,
        path::SearchDecision::Unknown => false,
    };
    selected_ready && search_paths && edge
}

fn complete_search_decision_is_negative_only_with_resolved_evidence(
    source_present: bool,
    target_present: bool,
    unresolved: usize,
    complete: bool,
) -> (no_known_path: bool)
    ensures no_known_path == (source_present && target_present && unresolved == 0 && complete),
{
    let selected = selection::classify_selection(source_present, target_present);
    let search = path::classify_search(0, unresolved, complete);
    let selected_ready = match selected {
        selection::SelectionDecision::Ready => true,
        selection::SelectionDecision::MissingSource => false,
        selection::SelectionDecision::MissingTarget => false,
    };
    let search_absent = match search {
        path::SearchDecision::NoKnownPath => true,
        path::SearchDecision::Paths => false,
        path::SearchDecision::Unknown => false,
    };
    selected_ready && search_absent
}

fn incomplete_or_unresolved_search_stays_unknown(
    unresolved: usize,
    complete: bool,
) -> (unknown: bool)
    ensures unknown == (unresolved > 0 || !complete),
{
    let search = path::classify_search(0, unresolved, complete);
    match search {
        path::SearchDecision::Unknown => true,
        path::SearchDecision::Paths => false,
        path::SearchDecision::NoKnownPath => false,
    }
}

fn selection_query_boundary_matches_endpoint_membership(
    source_present: bool,
    target_present: bool,
) -> (query: bool)
    ensures query == (source_present && target_present),
{
    match selection::classify_selection(source_present, target_present) {
        selection::SelectionDecision::MissingSource => false,
        selection::SelectionDecision::MissingTarget => false,
        selection::SelectionDecision::Ready => true,
    }
}

} // verus!
