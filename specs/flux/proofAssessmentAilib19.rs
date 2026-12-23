#![forbid(unsafe_code)]
#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_native_endpoint_kind_is_admitted() -> bool {
    production_query_core::coverage_scope_matches(true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn subnet_kind_is_rejected_by_endpoint_projection() -> bool {
    production_query_core::coverage_scope_matches(false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn incomplete_subnet_scope_does_not_block_complete_endpoint_scope() -> bool {
    let selected = production_query_core::coverage_scope_step(false, true, true, true);
    let nonmatching = production_query_core::coverage_scope_step_text(
        selected.0,
        selected.1,
        false,
        false,
    );
    production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn incomplete_wrong_kind_does_not_mark_any_selected_scope() -> bool {
    let unmatched = production_query_core::coverage_scope_step(false, true, false, false);
    production_query_core::coverage_scope_result(unmatched.0, unmatched.1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn incomplete_other_region_does_not_block_selected_endpoint_scope() -> bool {
    let selected = production_query_core::coverage_scope_step(false, true, true, true);
    let nonmatching = production_query_core::coverage_scope_step(
        selected.0,
        selected.1,
        false,
        false,
    );
    production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1)
}

fn main() {
    assert!(exact_native_endpoint_kind_is_admitted());
    assert!(!subnet_kind_is_rejected_by_endpoint_projection());
    assert!(incomplete_subnet_scope_does_not_block_complete_endpoint_scope());
    assert!(!incomplete_wrong_kind_does_not_mark_any_selected_scope());
    assert!(incomplete_other_region_does_not_block_selected_endpoint_scope());
}
