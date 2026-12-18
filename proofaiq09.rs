#[path = "crates/assessment/src/query/q09/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[flux::sig(fn(method: u8, rows: usize, bytes: usize, deadline_ms: u64) -> bool[decision::authorize_limits(method, rows, bytes, deadline_ms).is_some()])]
fn flux_authorized_call_limits(method: u8, rows: usize, bytes: usize, deadline_ms: u64) -> bool {
    decision::authorize_limits(method, rows, bytes, deadline_ms).is_some()
}

#[cfg(flux)]
#[flux::sig(fn(bytes: usize) -> bool[bytes <= decision::MAX_RESPONSE_BYTES])]
fn flux_response_boundary(bytes: usize) -> bool {
    decision::response_size_is_bounded(bytes)
}

#[cfg(inventory_verus)]
verus! {
    fn production_authorization_preserves_exact_limits(method: u8, rows: usize, bytes: usize, deadline_ms: u64) {
        let authorized = decision::authorize_limits(method, rows, bytes, deadline_ms);
        match authorized {
            Some(limits) => {
                assert(method <= decision::METHOD_NAMED_QUERY);
                assert(limits.max_rows == rows);
                assert(limits.max_bytes == bytes);
                assert(limits.deadline_ms == deadline_ms);
                assert(limits.max_rows > 0);
                assert(limits.max_bytes >= decision::MIN_RESULT_BYTES);
                assert(limits.deadline_ms > 0);
            }
            None => {}
        }
    }

    fn production_authorization_is_allowlisted(method: u8, rows: usize, bytes: usize, deadline_ms: u64) {
        let authorized = decision::authorize_limits(method, rows, bytes, deadline_ms);
        if let Some(limits) = authorized {
            assert(method <= decision::METHOD_NAMED_QUERY);
            assert(limits.max_rows > 0);
            assert(limits.max_bytes >= decision::MIN_RESULT_BYTES);
            assert(limits.deadline_ms <= decision::MAX_NAMED_QUERY_DEADLINE_MS);
            assert(limits.deadline_ms > 0);
        }
    }

    fn production_response_size_is_bounded(bytes: usize) {
        let accepted = decision::response_size_is_bounded(bytes);
        assert(accepted == (bytes <= decision::MAX_RESPONSE_BYTES));
    }
}
