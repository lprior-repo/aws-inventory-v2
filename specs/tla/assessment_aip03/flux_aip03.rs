#![allow(unexpected_cfgs)]

extern crate flux_core;

// Flux checks the production implementations through thin typed wrappers;
// no AIP03 selection or pricing policy is reimplemented here.
#[path = "../../../crates/assessment/src/prices/p03/decision/numeric.rs"]
mod p03_numeric;

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(begin: i128, limit: i128) -> bool[begin >= 0 && limit > begin])]
fn aip03_finite_tier_bounds_valid(begin: i128, limit: i128) -> bool {
    p03_numeric::finite_tier_bounds_valid(begin, limit)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(begin: i128) -> bool[begin >= 0])]
fn aip03_open_tier_bounds_valid(begin: i128) -> bool {
    p03_numeric::open_tier_bounds_valid(begin)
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
