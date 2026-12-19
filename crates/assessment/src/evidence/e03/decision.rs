#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(spent: u64, next: u64, limit: u64) -> bool[
    spent <= limit && next <= limit && spent + next <= limit
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (spent as int + next as int <= limit as int),
))]
pub fn cost_admitted(spent: u64, next: u64, limit: u64) -> bool {
    match spent.checked_add(next) {
        Some(total) => total <= limit,
        None => false,
    }
}

/// A query may only be published after the batch succeeded, every prior
/// page completed, the current page completed, and no continuation token
/// remains.
pub fn published_after_page(
    batch_succeeded: bool,
    previous_pages_complete: bool,
    current_page_complete: bool,
    has_next_token: bool,
) -> bool {
    batch_succeeded && previous_pages_complete && current_page_complete && !has_next_token
}

/// A page response is valid only within the response-byte limit, with the
/// token-size bound, a token presence flag consistent with the token byte
/// count, and approved provenance.
pub fn page_response_valid(
    bytes: usize,
    response_limit: usize,
    token_present: bool,
    token_bytes: usize,
    provenance: bool,
) -> bool {
    bytes <= response_limit
        && token_bytes <= super::MAX_TOKEN_BYTES
        && token_present == (token_bytes > 0)
        && provenance
}
