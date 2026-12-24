#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wbalancing03/flux_core.rs"]
mod decision;

use decision::{
    inputs_admitted, interval_fresh, load_balancer_unattached, reserved_quantity_within,
    reserved_units_agree, target_group_unreferenced, LOOKBACK_MS, LOOKBACK_SCALED_HOURS,
};
use vstd::prelude::*;

verus! {

fn thirty_day_boundary_is_fresh() {
    let fresh = interval_fresh(0, LOOKBACK_MS, LOOKBACK_MS);
    assert(fresh);
}

fn one_millisecond_past_thirty_days_is_stale() {
    let stale = interval_fresh(0, 0, LOOKBACK_MS + 1);
    assert(!stale);
}

fn reserved_hours_at_one_unit_bound() {
    let within = reserved_quantity_within(LOOKBACK_SCALED_HOURS, 1);
    assert(within);
    let over = reserved_quantity_within(LOOKBACK_SCALED_HOURS + 1, 1);
    assert(!over);
}

fn reserved_units_and_hours_agree() {
    let agree = reserved_units_agree(0, 0);
    assert(agree);
    let conflict = reserved_units_agree(1, 0);
    assert(!conflict);
}

fn target_group_without_references_is_unattached() {
    let free = target_group_unreferenced(0, 0, 0);
    assert(free);
    let listener = target_group_unreferenced(1, 0, 0);
    assert(!listener);
    let rule = target_group_unreferenced(0, 1, 0);
    assert(!rule);
    let asg = target_group_unreferenced(0, 0, 1);
    assert(!asg);
}

fn load_balancer_without_targets_is_unattached() {
    let unattached = load_balancer_unattached(0);
    assert(unattached);
    let attached = load_balancer_unattached(1);
    assert(!attached);
}

fn kind_source_unit_and_signal_must_all_match() {
    let admitted = inputs_admitted(true, true, true, true);
    assert(admitted);
    let wrong_kind = inputs_admitted(false, true, true, true);
    assert(!wrong_kind);
    let wrong_source = inputs_admitted(true, false, true, true);
    assert(!wrong_source);
    let wrong_unit = inputs_admitted(true, true, false, true);
    assert(!wrong_unit);
    let wrong_signal = inputs_admitted(true, true, true, false);
    assert(!wrong_signal);
}

fn reserved_quantity_never_exceeds_billed_units(quantity: i128, units: i128) -> (result: bool)
    requires
        0 <= units,
        units <= 65535,
    ensures
        result ==> 0 <= quantity && quantity <= LOOKBACK_SCALED_HOURS * units,
{
    reserved_quantity_within(quantity, units)
}

} // verus!

fn main() {}
