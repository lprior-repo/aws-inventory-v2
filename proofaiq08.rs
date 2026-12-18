#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11])]
fn flux_query_id_length_is_bounded(length: usize) -> bool {
    decision::query_id_length_is_bounded(length)
}

#[cfg(inventory_verus)]
verus! {
    fn production_query_id_length_guard(length: usize) {
        let accepted = decision::query_id_length_is_bounded(length);
        assert(accepted == (length >= 2 && length <= 11));
    }
}
