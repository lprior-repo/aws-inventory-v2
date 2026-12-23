#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wml01/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use decision::required_minimum_replicas;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == Some(3u64),))]
fn p95_two_requires_three_replicas() -> Option<u64> {
    required_minimum_replicas(2)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == Some(4u64),))]
fn p95_three_requires_four_replicas() -> Option<u64> {
    required_minimum_replicas(3)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.is_none(),))]
fn negative_concurrency_has_no_required_minimum() -> Option<u64> {
    required_minimum_replicas(-1)
}
