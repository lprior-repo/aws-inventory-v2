#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    #[cfg_attr(flux, flux::reflect)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PageDecision {
        Complete,
        Unavailable,
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageDecision {
    Complete,
    Unavailable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool) -> PageDecision{v:
        (complete && v == PageDecision::Complete)
            || (!complete && v == PageDecision::Unavailable)
    })
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == PageDecision::Complete) == complete,
))]
pub fn page_decision(complete: bool) -> PageDecision {
    match complete {
        true => PageDecision::Complete,
        false => PageDecision::Unavailable,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(spent: u64, next: u64, limit: u64) -> bool[if spent <= limit { next <= limit - spent } else { false }]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (spent as int + next as int <= limit as int),
))]
pub fn cost_admitted(spent: u64, next: u64, limit: u64) -> bool {
    match spent.checked_add(next) {
        Some(total) => total <= limit,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(complete: bool, prior: bool, current: bool, has_next: bool) -> bool{result: result == (complete && prior && current && !has_next)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (complete && prior && current && !has_next),
    result ==> complete && prior && current && !has_next,
    has_next ==> !result,
    !current ==> !result,
))]
pub fn published_after_page(
    complete: bool,
    prior: bool,
    current: bool,
    has_next: bool,
) -> bool {
    complete && prior && current && !has_next
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: usize, limit: usize, has_token: bool, token_bytes: usize, provenance: bool) -> bool[
    bytes <= limit && token_bytes <= 4096 && (has_token == (token_bytes > 0)) && provenance
]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (bytes as int <= limit as int
        && token_bytes as int <= 4096
        && has_token == (token_bytes > 0)
        && provenance),
))]
pub fn page_response_valid(
    bytes: usize,
    limit: usize,
    has_token: bool,
    token_bytes: usize,
    provenance: bool,
) -> bool {
    bytes <= limit
        && token_bytes <= 4096
        && has_token == (token_bytes > 0)
        && provenance
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(limit: usize, spent: usize, next: usize) -> usize{remaining: remaining == (if spent <= limit { if next <= limit - spent { limit - spent - next } else { 0 } } else { 0 })}))]
#[cfg_attr(inventory_verus, verus_spec(remaining => ensures
    spent <= limit && next <= limit - spent ==> remaining as int == limit as int - spent as int - next as int,
))]
pub fn remaining_bytes(limit: usize, spent: usize, next: usize) -> usize {
    limit.saturating_sub(spent).saturating_sub(next)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(limit: u64, spent: u64, next: u64) -> u64{total: total == (if spent <= limit && next <= limit - spent { spent + next } else { spent })}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    spent <= limit && next <= limit - spent ==> result as int == spent as int + next as int,
))]
pub fn admitted_cost_total(limit: u64, spent: u64, next: u64) -> u64 {
    match spent.checked_add(next) {
        Some(total) if total <= limit => total,
        _ => spent,
    }
}
