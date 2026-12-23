#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws306/flux_core.rs"]
mod flux_core;

use flux_core::*;
use vstd::prelude::*;

verus! {

fn duplicate_replica_positive_quantity_is_a_finding() {
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), Some(true), Some(false), Some(1)) == Some(true));
}

fn required_dr_replica_is_not_a_finding() {
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), Some(true), Some(true), Some(1)) == Some(false));
}

fn distinct_replica_identity_is_not_a_finding() {
    assert(duplicate_replica_is_waste_spec(true, Some(false), Some(true), Some(true), Some(false), Some(1)) == Some(false));
}

fn distinct_recovery_domain_is_not_a_finding() {
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(false), Some(true), Some(false), Some(1)) == Some(false));
}

fn missing_identity_owner_quantity_or_inventory_is_unassessed() {
    assert(duplicate_replica_is_waste_spec(false, Some(true), Some(true), Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste_spec(true, None, Some(true), Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste_spec(true, Some(true), None, Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), None, Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), Some(true), None, Some(1)) == None);
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), Some(true), Some(false), None) == None);
}

fn zero_duplicate_quantity_is_not_a_finding() {
    assert(duplicate_replica_is_waste_spec(true, Some(true), Some(true), Some(true), Some(false), Some(0)) == Some(false));
}

fn exact_expiry_boundary_is_a_finding() {
    assert(expired_at_least_31_days_spec(0u64, 2_678_400_000u64));
}

fn one_millisecond_short_is_not_a_finding() {
    assert(!expired_at_least_31_days_spec(0u64, 2_678_399_999u64));
}

fn future_expiry_is_not_a_finding() {
    assert(!expired_at_least_31_days_spec(1u64, 2_678_400_000u64));
}

fn expiry_subtraction_is_saturating_for_future_deadlines() {
    assert(!expired_at_least_31_days_spec(u64::MAX, 0));
}

fn main() {}

} // verus!
