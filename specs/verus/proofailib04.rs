#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

fn main() {}

use vstd::prelude::*;

verus! {
    fn matching_complete_coverage_is_admitted() -> (admitted: bool)
        ensures admitted,
    {
        decision_core::coverage_scope_result(true, true)
    }

    fn incomplete_matching_scope_is_rejected() -> (admitted: bool)
        ensures !admitted,
    {
        decision_core::coverage_scope_result(true, false)
    }

    fn absent_matching_scope_is_rejected() -> (admitted: bool)
        ensures !admitted,
    {
        decision_core::coverage_scope_result(false, true)
    }

    fn unmatched_scope_never_admits() {
        let admitted = decision_core::coverage_scope_result(false, false);
        assert(!admitted);
    }

    fn kind_mismatched_scope_never_matches() {
        let subject_miss = decision_core::coverage_scope_matches(false, true, true);
        assert(!subject_miss);
        let account_miss = decision_core::coverage_scope_matches(true, false, true);
        assert(!account_miss);
        let region_miss = decision_core::coverage_scope_matches(true, true, false);
        assert(!region_miss);
        let exact = decision_core::coverage_scope_matches(true, true, true);
        assert(exact);
    }

    fn vpc_kind_identity_is_exact() {
        let vpc: &[u8] = &[97, 119, 115, 58, 58, 101, 99, 50, 58, 58, 118, 112, 99];
        let same = decision_core::native_kind_equality(vpc, vpc);
        assert(same);
        let subnet: &[u8] = &[97, 119, 115, 58, 58, 101, 99, 50, 58, 58, 115, 117, 98, 110, 101, 116];
        let different = decision_core::native_kind_equality(vpc, subnet);
        assert(!different);
        let truncated: &[u8] = &[97, 119, 115, 58, 58, 101, 99, 50, 58, 58, 118, 112];
        let shorter = decision_core::native_kind_equality(vpc, truncated);
        assert(!shorter);
    }

    fn scope_step_separates_match_from_completeness() {
        let (has_mismatch, all_mismatch) = decision_core::coverage_scope_step(false, true, false, true);
        assert(!has_mismatch);
        assert(all_mismatch);
        let (has_match, all_match) = decision_core::coverage_scope_step(false, true, true, true);
        assert(has_match);
        assert(all_match);
        let (has_partial, all_partial) = decision_core::coverage_scope_step(false, true, true, false);
        assert(has_partial);
        assert(!all_partial);
    }

    fn identity_repeat_gate_blocks_conflict_only() {
        let consistent = decision_core::identity_repeat_is_consistent(true, true);
        assert(consistent);
        let conflicting = decision_core::identity_repeat_is_consistent(true, false);
        assert(!conflicting);
        let distinct = decision_core::identity_repeat_is_consistent(false, false);
        assert(distinct);
    }

    fn projection_gate_requires_every_condition() {
        let safe = decision_core::projection_is_safe(true, true, true, true, true);
        assert(safe);
        let kind_unsafe = decision_core::projection_is_safe(false, true, true, true, true);
        assert(!kind_unsafe);
        let scope_unsafe = decision_core::projection_is_safe(true, true, false, true, true);
        assert(!scope_unsafe);
        let detail_unsafe = decision_core::projection_is_safe(true, true, true, true, false);
        assert(!detail_unsafe);
    }
}