#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork06/decision.rs"]
mod network06_decision;

#[flux::sig(fn() -> bool[true])]
pub fn accepts_exact_threshold_and_lookback() -> bool {
    network06_decision::threshold_met(
        10_000_000_000i128,
        2_592_000_000u64,
        2_592_000_000u64,
        2_592_000_000u64,
        10_000_000_000i128,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_above_threshold() -> bool {
    network06_decision::threshold_met(
        10_000_000_001i128,
        2_592_000_001u64,
        2_592_000_001u64,
        2_592_000_000u64,
        10_000_000_000i128,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_below_quantity_threshold() -> bool {
    network06_decision::threshold_met(
        9_999_999_999i128,
        2_592_000_000u64,
        2_592_000_000u64,
        2_592_000_000u64,
        10_000_000_000i128,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_short_observation_interval() -> bool {
    network06_decision::threshold_met(
        10_000_000_000i128,
        2_591_999_999u64,
        2_592_000_000u64,
        2_592_000_000u64,
        10_000_000_000i128,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_short_dependency_lookback() -> bool {
    network06_decision::threshold_met(
        10_000_000_000i128,
        2_592_000_000u64,
        2_591_999_999u64,
        2_592_000_000u64,
        10_000_000_000i128,
    )
}
