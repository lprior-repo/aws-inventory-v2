#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wdynamodb03/flux_core.rs"]
mod decision;

#[flux::sig(fn() -> Option<i128[68]>[true])]
pub fn production_capacity_p95_25() -> Option<i128> {
    decision::removable_capacity(100, 25, 20)
}

#[flux::sig(fn() -> Option<i128[0]>[true])]
pub fn production_capacity_p95_80() -> Option<i128> {
    decision::removable_capacity(100, 80, 20)
}

#[flux::sig(fn() -> Option<i128[1]>[true])]
pub fn production_capacity_p95_79() -> Option<i128> {
    decision::removable_capacity(100, 79, 20)
}

#[flux::sig(fn() -> Option<i128[720]>[true])]
pub fn production_capacity_monthly_rate_one() -> Option<i128> {
    decision::monthly_capacity_premium(1, 1)
}

#[flux::sig(fn() -> Option<i128[97920]>[true])]
pub fn production_capacity_monthly_rate_two() -> Option<i128> {
    decision::monthly_capacity_premium(68, 2)
}
