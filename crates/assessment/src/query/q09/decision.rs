#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(rows: int, bytes: int, deadline: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorizedLimits {
    #[cfg_attr(flux, flux::field(usize[rows]))]
    pub max_rows: usize,
    #[cfg_attr(flux, flux::field(usize[bytes]))]
    pub max_bytes: usize,
    #[cfg_attr(flux, flux::field(u64[deadline]))]
    pub deadline_ms: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const METHOD_SEARCH: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub const METHOD_PATH: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub const METHOD_HISTORY: u8 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub const METHOD_NAMED_QUERY: u8 = 3;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MIN_RESULT_BYTES: usize = 1_024;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_RESPONSE_BYTES: usize = 8_388_608;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_SEARCH_ROWS: usize = 1_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_SEARCH_BYTES: usize = 1_048_576;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_SEARCH_DEADLINE_MS: u64 = 5_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_PATH_ROWS: usize = 256;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_PATH_BYTES: usize = 1_048_576;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_PATH_DEADLINE_MS: u64 = 5_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_HISTORY_ROWS: usize = 1_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_HISTORY_BYTES: usize = 1_048_576;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_HISTORY_DEADLINE_MS: u64 = 5_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_NAMED_QUERY_ROWS: usize = 10_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_NAMED_QUERY_BYTES: usize = 8_388_608;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_NAMED_QUERY_DEADLINE_MS: u64 = 60_000;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn valid_limits_model(method: u8, max_rows: usize, max_bytes: usize, deadline_ms: u64) -> bool {
        max_rows > 0 && max_bytes >= MIN_RESULT_BYTES && deadline_ms > 0
            && ((method == METHOD_SEARCH && max_rows <= MAX_SEARCH_ROWS && max_bytes <= MAX_SEARCH_BYTES && deadline_ms <= MAX_SEARCH_DEADLINE_MS)
                || (method == METHOD_PATH && max_rows <= MAX_PATH_ROWS && max_bytes <= MAX_PATH_BYTES && deadline_ms <= MAX_PATH_DEADLINE_MS)
                || (method == METHOD_HISTORY && max_rows <= MAX_HISTORY_ROWS && max_bytes <= MAX_HISTORY_BYTES && deadline_ms <= MAX_HISTORY_DEADLINE_MS)
                || (method == METHOD_NAMED_QUERY && max_rows <= MAX_NAMED_QUERY_ROWS && max_bytes <= MAX_NAMED_QUERY_BYTES && deadline_ms <= MAX_NAMED_QUERY_DEADLINE_MS))
    }
}

#[cfg_attr(flux, flux::sig(fn(
    method: u8,
    max_rows: usize,
    max_bytes: usize,
    deadline_ms: u64,
) -> bool[
    method == METHOD_SEARCH && max_rows > 0 && max_rows <= MAX_SEARCH_ROWS && max_bytes >= MIN_RESULT_BYTES && max_bytes <= MAX_SEARCH_BYTES && deadline_ms > 0 && deadline_ms <= MAX_SEARCH_DEADLINE_MS
    || method == METHOD_PATH && max_rows > 0 && max_rows <= MAX_PATH_ROWS && max_bytes >= MIN_RESULT_BYTES && max_bytes <= MAX_PATH_BYTES && deadline_ms > 0 && deadline_ms <= MAX_PATH_DEADLINE_MS
    || method == METHOD_HISTORY && max_rows > 0 && max_rows <= MAX_HISTORY_ROWS && max_bytes >= MIN_RESULT_BYTES && max_bytes <= MAX_HISTORY_BYTES && deadline_ms > 0 && deadline_ms <= MAX_HISTORY_DEADLINE_MS
    || method == METHOD_NAMED_QUERY && max_rows > 0 && max_rows <= MAX_NAMED_QUERY_ROWS && max_bytes >= MIN_RESULT_BYTES && max_bytes <= MAX_NAMED_QUERY_BYTES && deadline_ms > 0 && deadline_ms <= MAX_NAMED_QUERY_DEADLINE_MS
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(allowed => ensures allowed == valid_limits_model(method, max_rows, max_bytes, deadline_ms),)
)]
fn valid_limits(method: u8, max_rows: usize, max_bytes: usize, deadline_ms: u64) -> bool {
    if !method_is_allowlisted(method) {
        return false;
    }
    let (row_limit, byte_limit, deadline_limit) = match method {
        METHOD_SEARCH => (MAX_SEARCH_ROWS, MAX_SEARCH_BYTES, MAX_SEARCH_DEADLINE_MS),
        METHOD_PATH => (MAX_PATH_ROWS, MAX_PATH_BYTES, MAX_PATH_DEADLINE_MS),
        METHOD_HISTORY => (MAX_HISTORY_ROWS, MAX_HISTORY_BYTES, MAX_HISTORY_DEADLINE_MS),
        METHOD_NAMED_QUERY => (
            MAX_NAMED_QUERY_ROWS,
            MAX_NAMED_QUERY_BYTES,
            MAX_NAMED_QUERY_DEADLINE_MS,
        ),
        _ => return false,
    };
    max_rows > 0
        && max_rows <= row_limit
        && max_bytes >= MIN_RESULT_BYTES
        && max_bytes <= byte_limit
        && deadline_ms > 0
        && deadline_ms <= deadline_limit
}

#[cfg_attr(flux, flux::sig(fn(method: u8, max_rows: usize, max_bytes: usize, deadline_ms: u64) -> bool[authorize_limits(method, max_rows, max_bytes, deadline_ms).is_some() == valid_limits(method, max_rows, max_bytes, deadline_ms)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result.is_some() == valid_limits_model(method, max_rows, max_bytes, deadline_ms)
            && (valid_limits_model(method, max_rows, max_bytes, deadline_ms) ==>
                result == Some(AuthorizedLimits { max_rows, max_bytes, deadline_ms })),
    )
)]
pub fn authorize_limits(
    method: u8,
    max_rows: usize,
    max_bytes: usize,
    deadline_ms: u64,
) -> Option<AuthorizedLimits> {
    if !valid_limits(method, max_rows, max_bytes, deadline_ms) {
        return None;
    }
    Some(AuthorizedLimits {
        max_rows,
        max_bytes,
        deadline_ms,
    })
}

#[cfg_attr(flux, flux::sig(fn(frame_bytes: usize) -> bool[frame_bytes > 0 && frame_bytes <= 1_048_576]))]
#[cfg_attr(inventory_verus, verus_spec(bounded => ensures bounded == (frame_bytes > 0 && frame_bytes <= 1_048_576),))]
pub fn request_frame_is_bounded(frame_bytes: usize) -> bool {
    frame_bytes > 0 && frame_bytes <= 1_048_576
}

#[cfg_attr(flux, flux::sig(fn(response_bytes: usize) -> bool[response_bytes <= MAX_RESPONSE_BYTES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(bounded => ensures bounded == (response_bytes <= MAX_RESPONSE_BYTES),))]
pub fn response_size_is_bounded(response_bytes: usize) -> bool {
    response_bytes <= MAX_RESPONSE_BYTES
}

#[cfg_attr(
    flux,
    flux::sig(fn(method: u8) -> bool[method <= METHOD_NAMED_QUERY]),
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(allowed => ensures allowed == (method <= METHOD_NAMED_QUERY),)
)]
pub fn method_is_allowlisted(method: u8) -> bool {
    method <= METHOD_NAMED_QUERY
}
