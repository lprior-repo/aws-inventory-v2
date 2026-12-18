#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
#[flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11])]
fn flux_query_id_length_is_bounded(length: usize) -> bool {
    decision::query_id_length_is_bounded(length)
}

#[cfg(flux)]
#[flux::sig(fn(name_matches: bool, is_id_selector: bool) -> bool[(name_matches || is_id_selector)])]
fn flux_selector_is_resolved(name_matches: bool, is_id_selector: bool) -> bool {
    decision::selector_is_resolved(name_matches, is_id_selector)
}

#[cfg(flux)]
#[flux::sig(fn(first_byte: u8) -> bool[first_byte == 81])]
fn flux_query_prefix_matches(first_byte: u8) -> bool {
    decision::starts_with_query_prefix(first_byte)
}

#[cfg(inventory_verus)]
verus! {
    fn production_query_id_length_guard(length: usize) {
        let accepted = decision::query_id_length_is_bounded(length);
        assert(accepted == (length >= 2 && length <= 11));
    }

    fn production_query_prefix_decision(first_byte: u8) {
        let matches = decision::starts_with_query_prefix(first_byte);
        assert(matches == (first_byte == 81));
    }

    fn production_selector_decision(name_matches: bool, is_id_selector: bool) {
        let resolved = decision::selector_is_resolved(name_matches, is_id_selector);
        assert(resolved == (name_matches || is_id_selector));
    }
}
