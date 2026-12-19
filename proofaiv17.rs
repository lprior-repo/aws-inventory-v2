#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[path = "crates/assessment/src/maps/html/decision.rs"]
mod html_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(
    flux,
    flux::sig(fn(requested: usize, maximum: usize) -> usize[if requested < maximum { requested } else { maximum }])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(bounded => ensures bounded == if requested < maximum { requested } else { maximum })
)]
fn bounded_limit_via_production(requested: usize, maximum: usize) -> usize {
    html_decision::bounded_limit(requested, maximum)
}

#[cfg_attr(
    flux,
    flux::sig(fn(value: usize, limit: usize) -> bool[value <= limit])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (value <= limit))
)]
fn within_limit_via_production(value: usize, limit: usize) -> bool {
    html_decision::within_limit(value, limit)
}

#[cfg(inventory_verus)]
verus! {
    fn main() {
        let zero = bounded_limit_via_production(0, 8);
        let exact = bounded_limit_via_production(8, 8);
        let over = bounded_limit_via_production(9, 8);
        assert(zero == 0);
        assert(exact == 8);
        assert(over == 8);
        let none = within_limit_via_production(0, 0);
        let exact_limit = within_limit_via_production(8, 8);
        let over_limit = within_limit_via_production(9, 8);
        assert(none);
        assert(exact_limit);
        assert(!over_limit);
        assert(zero <= 0 && zero <= 8);
        assert(exact <= 8 && exact <= 8);
        assert(over <= 9 && over <= 8);
        let maximum = bounded_limit_via_production(usize::MAX, 8);
        assert(maximum == 8);
        assert(maximum <= usize::MAX && maximum <= 8);
    }
}

#[cfg(not(inventory_verus))]
fn main() {
    let _ = bounded_limit_via_production(9, 8);
}
