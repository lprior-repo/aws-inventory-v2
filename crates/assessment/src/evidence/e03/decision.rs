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

/// A page may only be published after every preceding page completed and
/// its own provenance marker is absent (a present provenance marker means
/// the page carried unapproved metadata).
pub fn published_after_page(
    page_complete: bool,
    previous_pages_complete: bool,
    token_valid: bool,
    provenance_present: bool,
) -> bool {
    page_complete && previous_pages_complete && token_valid && !provenance_present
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
