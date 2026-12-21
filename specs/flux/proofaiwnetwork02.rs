#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork02/mod.rs"]
mod wnetwork02;

#[flux::sig(fn() -> bool[true])]
pub fn exact_zero_is_not_active() -> bool {
    !wnetwork02::active_traffic(0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn one_byte_above_zero_is_active() -> bool {
    wnetwork02::active_traffic(1, 0)
}
#[flux::sig(fn() -> bool[true])]
pub fn threshold_is_inactive() -> bool {
    !wnetwork02::active_traffic(0, 0)
}

#[flux::sig(fn(observed: i128{observed < 0}) -> bool[false])]
pub fn negative_observation_is_not_active(observed: i128) -> bool {
    wnetwork02::active_traffic(observed, 0)
}
