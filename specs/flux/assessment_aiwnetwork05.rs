#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
mod wnetwork05;

#[flux::sig(fn(amount: u64) -> bool[amount >= 1000000])]
fn production_threshold(amount: u64) -> bool {
    wnetwork05::threshold_met(amount)
}

#[flux::sig(fn() -> bool[false])]
fn below_threshold_is_rejected() -> bool {
    wnetwork05::threshold_met(999_999)
}

#[flux::sig(fn() -> bool[true])]
fn exact_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_000)
}

#[flux::sig(fn() -> bool[true])]
fn above_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_001)
}

#[flux::sig(fn(quantity: u64, hours: u64, price: u64) -> Option<u64>)]
fn production_checked_amount(quantity: u64, hours: u64, price: u64) -> Option<u64> {
    wnetwork05::priced_amount(quantity, hours, price)
}
