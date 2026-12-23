#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod decision;

#[flux::sig(fn(hours: i128) -> bool{result: result == (hours == 0)})]
pub fn production_zero_usage_boundary(hours: i128) -> bool {
    decision::eligible_usage_is_zero(hours)
}
