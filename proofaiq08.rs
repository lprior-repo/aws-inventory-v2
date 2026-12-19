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
#[flux::sig(fn(name_known: bool, is_id_selector: bool) -> bool[name_known || is_id_selector])]
fn flux_selector_branch_is_resolvable(name_known: bool, is_id_selector: bool) -> bool {
    decision::selector_branch_is_resolvable(name_known, is_id_selector)
}

#[cfg(flux)]
#[flux::sig(fn(found: bool) -> bool[!found])]
fn flux_id_is_unknown(found: bool) -> bool {
    decision::id_is_unknown(found)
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

    fn named_sample_name_match_is_resolvable(name_known: bool, is_id_selector: bool) {
        let resolvable = decision::selector_branch_is_resolvable(name_known, is_id_selector);
        assert(resolvable == (name_known || is_id_selector));
        assert(name_known ==> resolvable);
    }

    fn unmatched_selector_without_query_prefix_is_unknown(name_known: bool) {
        let resolvable = decision::selector_branch_is_resolvable(
            name_known,
            decision::starts_with_query_prefix(90),
        );
        assert(!name_known ==> !resolvable);
        assert(name_known ==> resolvable);
    }

    fn unknown_ids_are_excluded(found: bool) {
        let unknown = decision::id_is_unknown(found);
        assert(unknown == !found);
        assert(!found ==> unknown);
    }
}
