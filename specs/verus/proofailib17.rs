#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn complete_scope_is_admitted() {
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(false, true, true, true);
        assert(has_scope);
        assert(all_complete);
        let admitted = decision_core::coverage_scope_result(has_scope, all_complete);
        assert(admitted);
    }

    fn incomplete_scope_is_rejected() {
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(false, true, true, false);
        assert(has_scope);
        assert(!all_complete);
        let admitted = decision_core::coverage_scope_result(has_scope, all_complete);
        assert(!admitted);
    }

    fn absent_scope_is_rejected() {
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(false, true, false, false);
        assert(!has_scope);
        assert(all_complete);
        let admitted = decision_core::coverage_scope_result(has_scope, all_complete);
        assert(!admitted);
    }

    fn missing_scope_rejects_global_selection() {
        let missing_matches = decision_core::coverage_scope_matches(true, true, true);
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(false, true, missing_matches, false);
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(has_scope, all_complete, missing_matches, true);
        assert(has_scope);
        assert(!all_complete);
        let admitted = decision_core::coverage_scope_result(has_scope, all_complete);
        assert(!admitted);
    }

    fn unaffected_scope_remains_complete() {
        let missing_matches = decision_core::coverage_scope_matches(true, false, false);
        let unaffected_matches = decision_core::coverage_scope_matches(true, true, true);
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(false, true, missing_matches, false);
        let (has_scope, all_complete) =
            decision_core::coverage_scope_step(has_scope, all_complete, unaffected_matches, true);
        assert(has_scope);
        assert(all_complete);
        let admitted = decision_core::coverage_scope_result(has_scope, all_complete);
        assert(admitted);
    }

    fn main() {}
}
