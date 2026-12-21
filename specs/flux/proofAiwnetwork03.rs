#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production;

#[flux::sig(fn() -> bool[true])]
pub fn vpn_exact_threshold_is_idle() -> bool {
    production::within_threshold(1_000_000, 1_000_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn vpn_above_threshold_is_not_idle() -> bool {
    production::within_threshold(1_000_001, 1_000_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn negative_traffic_is_not_credible_idle_evidence() -> bool {
    production::within_threshold(-1, 1_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_lookback_is_complete() -> bool {
    production::interval_admits(604_800_000, 604_800_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn short_lookback_is_not_complete() -> bool {
    production::interval_admits(604_799_999, 604_800_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn empty_interval_is_not_complete() -> bool {
    production::interval_admits(0, 604_800_000)
}
