#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PublicationDecision {
    #[cfg_attr(flux, flux::variant(PublicationDecision[0]))]
    StagingFailed,
    #[cfg_attr(flux, flux::variant(PublicationDecision[1]))]
    ReadyForReplacement,
    #[cfg_attr(flux, flux::variant(PublicationDecision[2]))]
    ReplacementFailed,
    #[cfg_attr(flux, flux::variant(PublicationDecision[3]))]
    Indeterminate,
    #[cfg_attr(flux, flux::variant(PublicationDecision[4]))]
    Published,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    (decision == PublicationDecision::StagingFailed) == !(staging_complete && staged_bytes == required_bytes),
    (decision == PublicationDecision::ReadyForReplacement) == (staging_complete && staged_bytes == required_bytes && !replacement_started),
    (decision == PublicationDecision::ReplacementFailed) == (staging_complete && staged_bytes == required_bytes && replacement_started && !replacement_complete),
    (decision == PublicationDecision::Indeterminate) == (staging_complete && staged_bytes == required_bytes && replacement_started && replacement_complete && !outcome_confirmed),
    (decision == PublicationDecision::Published) == (staging_complete && staged_bytes == required_bytes && replacement_started && replacement_complete && outcome_confirmed),
))]
#[cfg_attr(flux, flux::sig(fn(
    staging_complete: bool,
    staged_bytes: usize,
    required_bytes: usize,
    replacement_started: bool,
    replacement_complete: bool,
    outcome_confirmed: bool,
) -> PublicationDecision[if !staging_complete || staged_bytes != required_bytes { 0 } else if !replacement_started { 1 } else if !replacement_complete { 2 } else if !outcome_confirmed { 3 } else { 4 }]))]
pub(crate) fn classify_publication(
    staging_complete: bool,
    staged_bytes: usize,
    required_bytes: usize,
    replacement_started: bool,
    replacement_complete: bool,
    outcome_confirmed: bool,
) -> PublicationDecision {
    if !staging_complete || staged_bytes != required_bytes {
        PublicationDecision::StagingFailed
    } else if !replacement_started {
        PublicationDecision::ReadyForReplacement
    } else if !replacement_complete {
        PublicationDecision::ReplacementFailed
    } else if !outcome_confirmed {
        PublicationDecision::Indeterminate
    } else {
        PublicationDecision::Published
    }
}
