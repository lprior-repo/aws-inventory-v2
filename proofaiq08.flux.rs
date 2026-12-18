#[path = "crates/assessment/src/query/q08/decision.rs"]
mod decision;

#[flux::sig(fn(length: usize) -> bool[length >= 2 && length <= 11])]
fn query_id_shape_is_bounded(length: usize) -> bool {
    decision::query_id_length_is_bounded(length)
}
