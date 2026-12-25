#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wbalancing01/threshold.rs"]
mod threshold;

#[flux::sig(fn() -> bool[true])]
pub fn exact_zero_threshold_matches() -> bool {
    threshold::count_at_threshold(0, 0)
}

#[flux::sig(fn() -> bool[false])]
pub fn active_target_is_above_threshold() -> bool {
    threshold::count_at_threshold(1, 0)
}

#[flux::sig(fn() -> bool[false])]
pub fn negative_signal_is_below_threshold() -> bool {
    threshold::count_at_threshold(-1, 0)
}

#[flux::sig(fn(count: i128) -> bool[count == 0])]
pub fn zero_threshold_has_no_positive_match(count: i128) -> bool {
    threshold::count_at_threshold(count, 0)
}
