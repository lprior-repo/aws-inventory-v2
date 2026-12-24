#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs04/flux_core.rs"]
mod flux_core;

use vstd::prelude::*;

verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (provisioned >= 4_000 && p95 <= 1_000)))]
fn io2_production_predicate(provisioned: i128, p95: i128) -> bool {
    flux_core::io2_qualifies(provisioned, p95)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (gib > 0 && days >= 30)))]
fn unmounted_production_predicate(gib: i128, days: i128) -> bool {
    flux_core::unmounted_qualifies(gib, days)
}

proof fn io2_predicate_contract_boundaries() {
    assert(call_ensures(io2_production_predicate, (4_000, 1_000), true));
    assert(call_ensures(io2_production_predicate, (3_999, 1), false));
    assert(call_ensures(io2_production_predicate, (4_000, 1_001), false));
    assert(call_ensures(io2_production_predicate, (2_000, 1), false));
    assert(call_ensures(io2_production_predicate, (0, 0), false));
}

proof fn unmounted_predicate_contract_boundaries() {
    assert(call_ensures(unmounted_production_predicate, (100, 30), true));
    assert(call_ensures(unmounted_production_predicate, (100, 29), false));
    assert(call_ensures(unmounted_production_predicate, (0, 30), false));
}

fn main() {}

}
