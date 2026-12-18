#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authorization {
    Reject,
    LocalOnly,
    LocalAndProvider,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(approved: bool, plan_matches: bool, revision_matches: bool, provider_requested: bool, provider_consent: bool) -> u8{code: code == if !approved || !plan_matches || !revision_matches { 0 } else if provider_requested && provider_consent { 2 } else { 1 }}))]
#[cfg_attr(inventory_verus, verus_spec(code => ensures code == if !approved || !plan_matches || !revision_matches { 0u8 } else if provider_requested && provider_consent { 2u8 } else { 1u8 }))]
pub fn authorization_code(
    approved: bool,
    plan_matches: bool,
    revision_matches: bool,
    provider_requested: bool,
    provider_consent: bool,
) -> u8 {
    if !approved || !plan_matches || !revision_matches {
        0
    } else if provider_requested && provider_consent {
        2
    } else {
        1
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if code == 0 {
    Authorization::Reject
} else if code == 1 {
    Authorization::LocalOnly
} else if code == 2 {
    Authorization::LocalAndProvider
} else {
    Authorization::Reject
}))]
pub fn authorization_from_code(code: u8) -> Authorization {
    match code {
        0 => Authorization::Reject,
        1 => Authorization::LocalOnly,
        2 => Authorization::LocalAndProvider,
        _ => Authorization::Reject,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn authorize(
    approved: bool,
    plan_matches: bool,
    revision_matches: bool,
    provider_requested: bool,
    provider_consent: bool,
) -> Authorization {
    authorization_from_code(authorization_code(
        approved,
        plan_matches,
        revision_matches,
        provider_requested,
        provider_consent,
    ))
}

impl Authorization {
    pub const fn code(self) -> u8 {
        match self {
            Self::Reject => 0,
            Self::LocalOnly => 1,
            Self::LocalAndProvider => 2,
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(authorization_code: u8, query_complete: bool, revision_matches: bool) -> bool{result: result == ((authorization_code == 1 || authorization_code == 2) && query_complete && revision_matches)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ((authorization_code == 1 || authorization_code == 2) && query_complete && revision_matches)))]
pub fn may_publish_citations(authorization_code: u8, query_complete: bool, revision_matches: bool) -> bool {
    (authorization_code == 1 || authorization_code == 2)
        && query_complete && revision_matches
}
