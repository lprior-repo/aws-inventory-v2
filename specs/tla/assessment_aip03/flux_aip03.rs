#![allow(unexpected_cfgs)]

extern crate flux_core;

// Flux checks the production implementations through thin typed wrappers;
// no AIP03 selection or pricing policy is reimplemented here.
#[path = "../../../crates/assessment/src/prices/p03/decision/numeric.rs"]
mod p03_numeric;

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(begin: i128, end: Option<i128>) -> bool[begin >= 0 && match end { Some(limit) => limit > begin, None => true }])]
fn aip03_tier_bounds_valid(begin: i128, end: Option<i128>) -> bool {
    p03_numeric::tier_bounds_valid(begin, end)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(remaining: i128, begin: i128, end: Option<i128>) -> Option<i128>)]
fn aip03_tier_quantity(
    remaining: i128,
    begin: i128,
    end: Option<i128>,
) -> Option<i128> {
    p03_numeric::tier_quantity(remaining, begin, end)
}

#[flux::sig(fn(accumulated: i128, next: i128) -> Option<i128>)]
fn aip03_checked_total(accumulated: i128, next: i128) -> Option<i128> {
    p03_numeric::checked_total(accumulated, next)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(rate_units: i128, quantity_units: i128) -> Option<(i128, i128)>)]
fn aip03_weighted_amount(
    rate_units: i128,
    quantity_units: i128,
) -> Option<(i128, i128)> {
    p03_numeric::weighted_amount(rate_units, quantity_units)
}
