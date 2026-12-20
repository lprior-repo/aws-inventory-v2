#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/report/html/decision.rs"]
mod production_standalone_html_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn selected_section_count_is_presented(selected: usize, projected: usize) -> (matches: bool)
    ensures
        matches == (selected == projected),
{
    production_standalone_html_decision::selected_matches_projected(selected, projected)
}

fn every_linked_finding_carries_a_local_anchor(linked: usize, anchored: usize) -> (linked_back: bool)
    ensures
        linked_back == (linked == anchored),
{
    production_standalone_html_decision::anchored_findings_are_linked(linked, anchored)
}

fn document_bytes_stay_inside_the_render_limit(actual: usize, limit: usize) -> (within: bool)
    ensures
        within == (actual <= limit),
{
    production_standalone_html_decision::within_render_limit(actual, limit)
}

fn every_window_entry_is_rendered(entries: usize, rendered: usize) -> (equal: bool)
    ensures
        equal == (entries == rendered),
{
    production_standalone_html_decision::window_entries_rendered(entries, rendered)
}

fn self_contained_document_excludes_network_assets(src: bool, href_network: bool) -> (absent: bool)
    ensures
        absent == (!src && !href_network),
{
    production_standalone_html_decision::external_assets_absent(src, href_network)
}

fn escaped_document_never_keeps_a_network_asset(src_present: bool, href_present: bool) -> (absent: bool)
    ensures
        !absent,
{
    // A document with either external reference kind is rejected: the decision
    // core cannot accept markup that injects a network asset.
    production_standalone_html_decision::external_assets_absent(src_present, href_present)
}

fn oversized_document_is_rejected(actual: usize, limit: usize) -> (within: bool)
    ensures
        actual > limit ==> !within,
{
    production_standalone_html_decision::within_render_limit(actual, limit)
}

} // verus!
