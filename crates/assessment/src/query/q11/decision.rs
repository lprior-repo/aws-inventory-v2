#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authorization {
    #[cfg_attr(flux, flux::variant(Authorization[0]))]
    Reject,
    #[cfg_attr(flux, flux::variant(Authorization[1]))]
    LocalOnly,
    #[cfg_attr(flux, flux::variant(Authorization[2]))]
    LocalAndProvider,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(approved: bool, plan_matches: bool, revision_matches: bool, provider_requested: bool, provider_consent: bool) -> Authorization{result: result == if !approved || !plan_matches || !revision_matches { Authorization::Reject } else if provider_requested && provider_consent { Authorization::LocalAndProvider } else { Authorization::LocalOnly }}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !approved || !plan_matches || !revision_matches {
        Authorization::Reject
    } else if provider_requested && provider_consent {
        Authorization::LocalAndProvider
    } else {
        Authorization::LocalOnly
    }
))]
pub fn authorize(
    approved: bool,
    plan_matches: bool,
    revision_matches: bool,
    provider_requested: bool,
    provider_consent: bool,
) -> Authorization {
    if !approved || !plan_matches || !revision_matches {
        Authorization::Reject
    } else if provider_requested && provider_consent {
        Authorization::LocalAndProvider
    } else {
        Authorization::LocalOnly
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(query_complete: bool, revision_matches: bool) -> bool{trusted: trusted == (query_complete && revision_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(trusted => ensures
    trusted == (query_complete && revision_matches),
))]
pub fn citations_are_trusted(query_complete: bool, revision_matches: bool) -> bool {
    query_complete && revision_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(authorization: Authorization, query_complete: bool, revision_matches: bool) -> bool{result: result == (authorization != Authorization::Reject && query_complete && revision_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (authorization != Authorization::Reject && query_complete && revision_matches)))]
pub fn may_publish_citations(authorization: Authorization, query_complete: bool, revision_matches: bool) -> bool {
    authorization != Authorization::Reject && citations_are_trusted(query_complete, revision_matches)
}
