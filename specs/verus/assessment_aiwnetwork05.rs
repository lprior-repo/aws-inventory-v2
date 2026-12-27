#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
mod wnetwork05;

use vstd::prelude::*;
use wnetwork05::*;

verus! {

// The production `priced_amount` ensures `result == priced_amount_spec(..)`, and
// that spec is `None` whenever either product leaves the u64 range. The witnesses
// below pin both sides of the overflow edge: the last fitting amount is priced, and
// the first overflowing amount (or quantity-hours product) is `None`, never wrapped.

fn priced_amount_last_fitting_witness() -> (result: Option<u64>)
    ensures
        result == Some(u64::MAX),
{
    priced_amount(1, 1, u64::MAX)
}

fn priced_amount_first_amount_overflow_witness() -> (result: Option<u64>)
    ensures
        result == None::<u64>,
{
    priced_amount(1, 2, u64::MAX)
}

fn priced_amount_unit_hours_overflow_witness() -> (result: Option<u64>)
    ensures
        result == None::<u64>,
{
    priced_amount(u64::MAX, 2, 1)
}

} // verus!
