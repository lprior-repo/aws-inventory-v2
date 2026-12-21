#[cfg(not(flux))]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

#[cfg(not(flux))]
#[path = "crates/assessment/src/ops/o24/decision.rs"]
mod production_decision;

#[cfg(flux)]
#[path = "crates/assessment/src/ops/o24/decision.rs"]
mod flux_production_decision;

#[cfg(flux)]
fn interval_contract(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool {
    flux_production_decision::interval_covers(start, end, outer_start, outer_end)
}

#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(
    julian_day: i64{-106_751_991_167_300 <= julian_day && julian_day <= 106_751_991_167_300},
    second_of_day: i64{-9_223_372_036_854_775_808 <= second_of_day && second_of_day <= 9_223_372_036_854_775_807}
) -> Option<i64[86_400 * julian_day + second_of_day]>[
    86_400 * julian_day >= -9_223_372_036_854_775_808
        && 86_400 * julian_day <= 9_223_372_036_854_775_807
        && 86_400 * julian_day + second_of_day >= -9_223_372_036_854_775_808
        && 86_400 * julian_day + second_of_day <= 9_223_372_036_854_775_807
]))]
fn instant_contract(julian_day: i64, second_of_day: i64) -> Option<i64> {
    flux_production_decision::instant_key(julian_day, second_of_day)
}

#[cfg(not(flux))]
verus! {
fn interval_contract(start: i64, end: i64, outer_start: i64, outer_end: i64)
    -> (covers: bool)
    ensures covers == (outer_start <= start && start < end && end <= outer_end),
{
    production_decision::interval_covers(start, end, outer_start, outer_end)
}

fn instant_contract(julian_day: i64, second_of_day: i64)
    -> (key: Option<i64>)
    ensures key == production_decision::instant_key_result(julian_day, second_of_day),
{
    production_decision::instant_key(julian_day, second_of_day)
}

fn main() {}
}
