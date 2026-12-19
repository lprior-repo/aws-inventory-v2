#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

use super::{CloudKeyError, ScopeOutcome};

#[path = "logic.rs"]
pub(crate) mod logic;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    denied ==> result == ScopeOutcome::Inaccessible,
    !denied && valid ==> result == ScopeOutcome::Unobserved,
    !denied && !valid ==> result == ScopeOutcome::Failed,
))]
pub(super) fn initial_scope_outcome(valid: bool, denied: bool) -> ScopeOutcome {
    match logic::initial_scope_class(valid, denied) {
        logic::SCOPE_UNOBSERVED => ScopeOutcome::Unobserved,
        logic::SCOPE_INACCESSIBLE => ScopeOutcome::Inaccessible,
        _ => ScopeOutcome::Failed,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (valid && !denied && !stopped)))]
#[cfg_attr(flux, flux::sig(fn(valid: bool, denied: bool, stopped: bool) -> bool[valid && !denied && !stopped]))]
pub(crate) fn admit_page(valid: bool, denied: bool, stopped: bool) -> bool {
    logic::admit_page(valid, denied, stopped)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(status: u16) -> Option<ScopeOutcome>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (status == 403) ==> result == Some(ScopeOutcome::Inaccessible),
    (status >= 200 && status < 300) ==> result == None,
    (status != 403 && (status < 200 || status >= 300)) ==> result == Some(ScopeOutcome::Failed),
))]
pub(crate) fn response_failure(status: u16) -> Option<ScopeOutcome> {
    match logic::response_class(status) {
        logic::RESPONSE_FORBIDDEN => Some(ScopeOutcome::Inaccessible),
        logic::RESPONSE_SUCCESS => None,
        _ => Some(ScopeOutcome::Failed),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn project_number_valid(project: &str) -> bool {
    logic::project_number_valid(project)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(token: Option<&str>, repeated: bool) -> Option<CloudKeyError>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    token == None ==> result == None,
    token != None && token.get_Some_0().len() == 0 ==> result == Some(CloudKeyError::TokenEmpty),
    token != None && token.get_Some_0().len() > 4096 ==> result == Some(CloudKeyError::TokenTooLong),
    token != None && token.get_Some_0().len() > 0 && token.get_Some_0().len() <= 4096 && repeated ==> result == Some(CloudKeyError::TokenCycle),
    token != None && token.get_Some_0().len() > 0 && token.get_Some_0().len() <= 4096 && !repeated ==> result == None,
))]
pub(crate) fn token_error(token: Option<&str>, repeated: bool) -> Option<CloudKeyError> {
    match logic::token_class(token.is_some(), token.map_or(0, str::len), repeated) {
        logic::TOKEN_ABSENT | logic::TOKEN_VALID => None,
        logic::TOKEN_EMPTY => Some(CloudKeyError::TokenEmpty),
        logic::TOKEN_TOO_LONG => Some(CloudKeyError::TokenTooLong),
        _ => Some(CloudKeyError::TokenCycle),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    final_page ==> result == Some(ScopeOutcome::Complete),
    !final_page && accepted_pages >= max_pages ==> result == Some(ScopeOutcome::Partial),
    !final_page && accepted_pages < max_pages ==> result == None,
))]
pub(crate) fn page_outcome(
    final_page: bool,
    accepted_pages: usize,
    max_pages: usize,
) -> Option<ScopeOutcome> {
    match logic::page_class(final_page, accepted_pages, max_pages) {
        logic::PAGE_COMPLETE => Some(ScopeOutcome::Complete),
        logic::PAGE_PARTIAL => Some(ScopeOutcome::Partial),
        _ => None,
    }
}
