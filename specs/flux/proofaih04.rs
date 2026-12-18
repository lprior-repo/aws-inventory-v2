#[path = "../../crates/assessment/src/history/h04/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn(wildcard_match: bool, canonical_match: bool) -> bool[wildcard_match || canonical_match]))]
fn unresolved_candidate_matches_either_index(wildcard_match: bool, canonical_match: bool) -> bool {
    decision::unresolved_reference_matches(wildcard_match, canonical_match)
}

#[cfg_attr(flux, flux::sig(fn(edge_complete: bool, applicable: bool, scopes_complete: bool) -> bool[edge_complete && applicable && scopes_complete]))]
fn selected_source_scope_is_complete(edge_complete: bool, applicable: bool, scopes_complete: bool) -> bool {
    decision::source_scope_complete(edge_complete, applicable, scopes_complete)
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, base_complete: bool, base_unresolved: bool) -> bool[!base_present && head_present && base_complete && !base_unresolved]))]
fn complete_new_dependency_is_admitted(base_present: bool, head_present: bool, base_complete: bool, base_unresolved: bool) -> bool {
    decision::edge_addition_admitted(base_present, head_present, base_complete, base_unresolved)
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool[base_present && !head_present && head_complete && !head_unresolved]))]
fn complete_resolved_absence_is_removal(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool {
    decision::edge_removal_admitted(base_present, head_present, head_complete, head_unresolved)
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool[base_present && !head_present && (head_unresolved || !head_complete)]))]
fn unverified_absence_is_uncertain(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool {
    decision::edge_removal_uncertain(base_present, head_present, head_complete, head_unresolved)
}
