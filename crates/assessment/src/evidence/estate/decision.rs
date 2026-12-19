#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EstateDecision {
    #[cfg_attr(flux, flux::variant(EstateDecision[0]))]
    Deployed,
    #[cfg_attr(flux, flux::variant(EstateDecision[1]))]
    Excluded,
    #[cfg_attr(flux, flux::variant(EstateDecision[2]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(EstateDecision[3]))]
    Unreadable,
}

#[cfg_attr(flux, flux::sig(
    fn(
        classified: EstateDecision[@code],
        row_readable: bool,
        evidence_complete: bool,
        requires_evidence: bool,
        ambiguous_evidence: bool
    ) -> EstateDecision[
        if !row_readable || (!evidence_complete && requires_evidence) { 3 }
        else if ambiguous_evidence { 2 }
        else { code }
    ]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!row_readable || (requires_evidence && !evidence_complete))
        ==> result == EstateDecision::Unreadable,
    row_readable && (!requires_evidence || evidence_complete)
        && !ambiguous_evidence ==> result == classified,
    evidence_complete && ambiguous_evidence && row_readable
        ==> result == EstateDecision::Unknown,
    result == EstateDecision::Deployed ==> row_readable
        && (!requires_evidence || evidence_complete)
        && !ambiguous_evidence
        && classified == EstateDecision::Deployed,
))]
pub(crate) fn decide(
    classified: EstateDecision,
    row_readable: bool,
    evidence_complete: bool,
    requires_evidence: bool,
    ambiguous_evidence: bool,
) -> EstateDecision {
    if !row_readable || (requires_evidence && !evidence_complete) {
        EstateDecision::Unreadable
    } else if ambiguous_evidence {
        EstateDecision::Unknown
    } else {
        classified
    }
}
