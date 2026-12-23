#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws306/flux_core.rs"]
mod flux_core;

use flux_core::*;
use vstd::prelude::*;

verus! {

fn duplicate_replica_positive_quantity_is_a_finding() {
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), Some(true), Some(false), Some(1)) == Some(true));
}

fn required_dr_replica_is_not_a_finding() {
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), Some(true), Some(true), Some(1)) == Some(false));
}

fn distinct_replica_identity_is_not_a_finding() {
    assert(duplicate_replica_is_waste(true, Some(false), Some(true), Some(true), Some(false), Some(1)) == Some(false));
}

fn distinct_recovery_domain_is_not_a_finding() {
    assert(duplicate_replica_is_waste(true, Some(true), Some(false), Some(true), Some(false), Some(1)) == Some(false));
}

fn missing_identity_owner_quantity_or_inventory_is_unassessed() {
    assert(duplicate_replica_is_waste(false, Some(true), Some(true), Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste(true, None, Some(true), Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste(true, Some(true), None, Some(true), Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), None, Some(false), Some(1)) == None);
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), Some(true), None, Some(1)) == None);
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), Some(true), Some(false), None) == None);
}

fn zero_duplicate_quantity_is_not_a_finding() {
    assert(duplicate_replica_is_waste(true, Some(true), Some(true), Some(true), Some(false), Some(0)) == Some(false));
}

fn exact_expiry_boundary_is_a_finding() {
    assert(expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000));
}

fn one_millisecond_short_is_not_a_finding() {
    assert(!expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000 - 1));
}

fn future_expiry_is_not_a_finding() {
    assert(!expired_at_least_31_days(1, 31 * 24 * 60 * 60 * 1000));
}

fn expiry_subtraction_is_saturating_for_future_deadlines() {
    assert(!expired_at_least_31_days(u64::MAX, 0));
}

fn main() {}

} // verus!
