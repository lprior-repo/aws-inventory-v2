#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/report/html/decision.rs"]
mod production_standalone_html_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn markup_escape_code_matches_every_html_significant_character(code: u32) -> (result: u8)
    ensures
        result == production_standalone_html_decision::escape_code_spec(code as int),
{
    production_standalone_html_decision::escape_code(code)
}

fn every_action_window_entry_is_emitted(entries: usize, rendered: usize) -> (equal: bool)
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

fn any_external_asset_reference_is_rejected(src_present: bool, href_present: bool) -> (absent: bool)
    ensures
        src_present || href_present ==> !absent,
{
    production_standalone_html_decision::external_assets_absent(src_present, href_present)
}

fn oversized_document_is_rejected(actual: usize, limit: usize) -> (within: bool)
    ensures
        actual > limit ==> !within,
{
    production_standalone_html_decision::within_render_limit(actual, limit)
}

}
