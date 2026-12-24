#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork06/decision.rs"]
mod network06_decision;

#[flux::sig(fn() -> bool[true])]
pub fn accepts_exact_hosted_zone_window() -> bool {
    network06_decision::evidence_window_sufficient(
        7_776_000_000u64,
        Some(7_776_000_000u64),
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_longer_hosted_zone_window() -> bool {
    network06_decision::evidence_window_sufficient(
        7_776_000_001u64,
        Some(7_776_000_001u64),
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_short_hosted_zone_window() -> bool {
    network06_decision::evidence_window_sufficient(
        7_775_999_999u64,
        Some(7_775_999_999u64),
        7_776_000_000u64,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_missing_hosted_zone_lookback() -> bool {
    network06_decision::evidence_window_sufficient(7_776_000_000u64, None, 7_776_000_000u64)
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_resolver_without_lookback_requirement() -> bool {
    network06_decision::evidence_window_sufficient(1u64, None, 0u64)
}
