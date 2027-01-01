#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, matches: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResolutionDecision {
    #[cfg_attr(flux, flux::variant(ResolutionDecision[0, 0]))]
    Pending,
    #[cfg_attr(flux, flux::variant(ResolutionDecision[1, 0]))]
    Unresolved,
    #[cfg_attr(flux, flux::variant((usize[1]) -> ResolutionDecision[2, 1]))]
    Resolved(usize),
    #[cfg_attr(flux, flux::variant((usize[@matches]) -> ResolutionDecision[3, matches]))]
    Ambiguous { matches: usize },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == super::identity::same_identity_spec(*target, *candidate),
))]
pub(super) fn identity_matches(
    target: &super::identity::IdentityKey<'_>,
    candidate: &super::identity::IdentityKey<'_>,
) -> bool {
    super::identity::same_identity(target, candidate)
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn classify_resolution_spec(
        scope_complete: bool,
        candidate_count: usize,
    ) -> ResolutionDecision {
        if !scope_complete {
            ResolutionDecision::Pending
        } else if candidate_count == 0 {
            ResolutionDecision::Unresolved
        } else if candidate_count == 1 {
            ResolutionDecision::Resolved(candidate_count)
        } else {
            ResolutionDecision::Ambiguous { matches: candidate_count }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    scope_complete: bool,
    candidate_count: usize,
) -> ResolutionDecision{v:
    v.code == (if !scope_complete { 0 }
        else if candidate_count == 0 { 1 }
        else if candidate_count == 1 { 2 }
        else { 3 })
    && v.matches == (if scope_complete { candidate_count } else { 0 })
    && (((v.code == 0 || v.code == 1) && v.matches == 0)
        || (v.code == 2 && v.matches == 1)
        || (v.code == 3 && v.matches > 1))
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_resolution_spec(scope_complete, candidate_count),
    (result is Unresolved) == (scope_complete && candidate_count == 0),
    (result is Resolved) == (scope_complete && candidate_count == 1),
    (result is Ambiguous) == (scope_complete && candidate_count > 1),
    match result {
        ResolutionDecision::Resolved(count) => count == candidate_count,
        ResolutionDecision::Ambiguous { matches } => matches == candidate_count,
        _ => true,
    },
))]
pub(super) fn classify_resolution(
    scope_complete: bool,
    candidate_count: usize,
) -> ResolutionDecision {
    if !scope_complete {
        ResolutionDecision::Pending
    } else if candidate_count == 0 {
        ResolutionDecision::Unresolved
    } else if candidate_count == 1 {
        ResolutionDecision::Resolved(candidate_count)
    } else {
        ResolutionDecision::Ambiguous {
            matches: candidate_count,
        }
    }
}
