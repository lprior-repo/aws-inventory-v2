#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
pub mod wnetwork05;

#[flux::sig(fn(amount: u64) -> bool[amount >= 1000000])]
pub fn production_threshold(amount: u64) -> bool {
    wnetwork05::threshold_met(amount)
}

#[flux::sig(fn() -> bool[false])]
pub fn below_threshold_is_rejected() -> bool {
    wnetwork05::threshold_met(999_999)
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn above_threshold_is_accepted() -> bool {
    wnetwork05::threshold_met(1_000_001)
}

#[flux::sig(fn(quantity: u64, hours: u64, price: u64) -> Option<u64{v: v == quantity * hours * price}>[hours == 0 || quantity <= u64::MAX / hours && (quantity * hours == 0 || price <= u64::MAX / (quantity * hours))])]
pub fn production_checked_amount(quantity: u64, hours: u64, price: u64) -> Option<u64> {
    wnetwork05::priced_amount(quantity, hours, price)
}

#[flux::sig(fn() -> Option<u64[60]>[true])]
pub fn checked_amount_fit_is_priced() -> Option<u64> {
    production_checked_amount(3, 4, 5)
}

#[flux::sig(fn() -> bool[true])]
pub fn checked_amount_overflow_is_unpriced() -> bool {
    match production_checked_amount(u64::MAX, 2, 1) {
        Some(_) => false,
        None => true,
    }
}
