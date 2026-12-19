#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateSelection {
    NoMatch,
    FirstMatch,
    AmbiguousSku,
    AmbiguousDimension,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    outcome == (if !candidate_matches {
        CandidateSelection::NoMatch
    } else if !already_selected {
        CandidateSelection::FirstMatch
    } else if same_sku {
        CandidateSelection::AmbiguousDimension
    } else {
        CandidateSelection::AmbiguousSku
    }),
))]
pub fn item_candidate_selection(
    already_selected: bool,
    candidate_matches: bool,
    same_sku: bool,
) -> CandidateSelection {
    if !candidate_matches {
        CandidateSelection::NoMatch
    } else if !already_selected {
        CandidateSelection::FirstMatch
    } else if same_sku {
        CandidateSelection::AmbiguousDimension
    } else {
        CandidateSelection::AmbiguousSku
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    outcome == (if !(candidate_matches && unit_matches) {
        CandidateSelection::NoMatch
    } else if !already_selected {
        CandidateSelection::FirstMatch
    } else if same_sku {
        CandidateSelection::AmbiguousDimension
    } else {
        CandidateSelection::AmbiguousSku
    }),
))]
pub fn item_unit_candidate_selection(
    already_selected: bool,
    candidate_matches: bool,
    unit_matches: bool,
    same_sku: bool,
) -> CandidateSelection {
    item_candidate_selection(
        already_selected,
        candidate_matches && unit_matches,
        same_sku,
    )
}
