#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;

#[flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11])]
fn query_id_shape_is_bounded(length: usize) -> bool {
    decision::query_id_length_is_bounded(length)
}

#[flux::sig(fn(name_known: bool, is_id_selector: bool) -> bool[name_known || is_id_selector])]
fn selector_shape_is_resolved(name_known: bool, is_id_selector: bool) -> bool {
    decision::selector_branch_is_resolvable(name_known, is_id_selector)
}

#[flux::sig(fn(found: bool) -> bool[!found])]
fn unknown_id_shape_is_excluded(found: bool) -> bool {
    decision::id_is_unknown(found)
}

#[flux::sig(fn(first_byte: u8) -> bool[first_byte == 81])]
fn query_prefix_is_exact(first_byte: u8) -> bool {
    decision::starts_with_query_prefix(first_byte)
}
