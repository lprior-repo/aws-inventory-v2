#[path = "../../crates/assessment/src/query/q08/decision.rs"]
mod q08_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn q08_id_length_guard_matches_its_boundary(length: usize)
        ensures q08_decision::query_id_length_is_bounded(length)
            == (length >= 2 && length <= 11)
    {
        let _accepted = q08_decision::query_id_length_is_bounded(length);
    }

    fn q08_query_prefix_matches_ascii_q(first_byte: u8)
        ensures q08_decision::starts_with_query_prefix(first_byte) == (first_byte == 81)
    {
        let _matches = q08_decision::starts_with_query_prefix(first_byte);
    }

    fn q08_selector_resolution_matches_name_or_canonical_id(name_matches: bool, is_id_selector: bool)
        ensures q08_decision::selector_is_resolved(name_matches, is_id_selector)
            == (name_matches || is_id_selector)
    {
        let _resolved = q08_decision::selector_is_resolved(name_matches, is_id_selector);
    }
}

