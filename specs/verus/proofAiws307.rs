#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws307/flux_core.rs"]
mod flux_core;

use flux_core::*;
use vstd::prelude::*;

verus! {

fn empty_inventory_positive_is_a_finding() {
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, Some(false), Some(false), Some(true)) == Some(true));
}

fn active_inventory_configuration_is_a_counterexample() {
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, Some(true), Some(false), Some(true)) == Some(false));
}

fn active_report_destination_is_a_counterexample() {
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, Some(false), Some(true), Some(true)) == Some(false));
}

fn configuration_history_missing_is_unassessed() {
    assert(inventory_destination_assessment_spec(true, 90, Some(0), false, Some(false), Some(false), Some(true)) == None);
}

fn objects_in_destination_are_a_counterexample() {
    assert(inventory_destination_assessment_spec(true, 90, Some(1), true, Some(false), Some(false), Some(true)) == Some(false));
}

fn incomplete_inventory_evidence_is_unassessed() {
    assert(inventory_destination_assessment_spec(false, 90, Some(0), true, Some(false), Some(false), Some(true)) == None);
    assert(inventory_destination_assessment_spec(true, 90, None, true, Some(false), Some(false), Some(true)) == None);
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, None, Some(false), Some(true)) == None);
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, Some(false), None, Some(true)) == None);
    assert(inventory_destination_assessment_spec(true, 90, Some(0), true, Some(false), Some(false), None) == None);
}

fn wrong_inventory_window_is_unassessed() {
    assert(inventory_destination_assessment_spec(true, 89, Some(0), true, Some(false), Some(false), Some(true)) == None);
    assert(inventory_destination_assessment_spec(true, 91, Some(0), true, Some(false), Some(false), Some(true)) == None);
}

fn unconsumed_analytics_positive_is_a_finding() {
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(0), true, Some(0), Some(true)) == Some(true));
}

fn analytics_consumer_read_is_a_counterexample() {
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(1), true, Some(0), Some(true)) == Some(false));
}

fn registered_consumer_is_a_counterexample_even_without_reads() {
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(0), true, Some(1), Some(true)) == Some(false));
}

fn missing_registered_consumer_scope_is_unassessed() {
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(0), false, Some(0), Some(true)) == None);
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(0), true, None, Some(true)) == None);
}

fn no_generated_exports_is_not_a_finding() {
    assert(analytics_exports_assessment_spec(true, 90, Some(0), Some(0), true, Some(0), Some(true)) == Some(false));
}

fn incomplete_analytics_evidence_is_unassessed() {
    assert(analytics_exports_assessment_spec(false, 90, Some(2), Some(0), true, Some(0), Some(true)) == None);
    assert(analytics_exports_assessment_spec(true, 90, None, Some(0), true, Some(0), Some(true)) == None);
    assert(analytics_exports_assessment_spec(true, 90, Some(2), None, true, Some(0), Some(true)) == None);
    assert(analytics_exports_assessment_spec(true, 90, Some(2), Some(0), true, Some(0), None) == None);
}

fn wrong_analytics_window_is_unassessed() {
    assert(analytics_exports_assessment_spec(true, 89, Some(2), Some(0), true, Some(0), Some(true)) == None);
    assert(analytics_exports_assessment_spec(true, 91, Some(2), Some(0), true, Some(0), Some(true)) == None);
}

fn exact_lookback_boundary() {
    assert(complete_90d_spec(90));
    assert(!complete_90d_spec(89));
    assert(!complete_90d_spec(91));
}

fn main() {}

} // verus!
