#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
mod wnetwork05;

use vstd::prelude::*;
use wnetwork05::*;

verus! {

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

}
