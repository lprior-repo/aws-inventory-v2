#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork06/decision.rs"]
mod network06_decision;

#[flux::sig(fn() -> bool[true])]
pub fn accepts_exact_hosted_zone_window() -> bool {
    network06_decision::window_meets_lookback(
        7_776_000_000u64,
        7_776_000_000u64,
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_longer_hosted_zone_window() -> bool {
    network06_decision::window_meets_lookback(
        7_776_000_001u64,
        7_776_000_001u64,
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_short_hosted_zone_window() -> bool {
    network06_decision::window_meets_lookback(
        7_775_999_999u64,
        7_775_999_999u64,
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_zero_lookback_for_hosted_zone() -> bool {
    network06_decision::window_meets_lookback(7_776_000_000u64, 0u64, 7_776_000_000u64)
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_resolver_without_lookback_requirement() -> bool {
    network06_decision::window_meets_lookback(1u64, 0u64, 0u64)
}
