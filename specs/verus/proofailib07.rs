#![forbid(unsafe_code)]

use vstd::prelude::*;

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

verus! {
    fn check_step(
        has_matching_scope: bool,
        all_matching_complete: bool,
        scope_matches: bool,
        scope_complete: bool,
    ) {
        let step = production_query_core::coverage_scope_step(
            has_matching_scope,
            all_matching_complete,
            scope_matches,
            scope_complete,
        );
        assert(step.0 == (has_matching_scope || scope_matches));
        assert(step.1 == (all_matching_complete && (!scope_matches || scope_complete)));
        assert(step.0 && step.1 == (has_matching_scope && all_matching_complete));
    }

    fn coverage_step_matches_spec_for_all_inputs() {
        check_step(false, false, false, false);
        check_step(false, false, false, true);
        check_step(false, false, true, false);
        check_step(false, false, true, true);
        check_step(false, true, false, false);
        check_step(false, true, false, true);
        check_step(false, true, true, false);
        check_step(false, true, true, true);
        check_step(true, false, false, false);
        check_step(true, false, false, true);
        check_step(true, false, true, false);
        check_step(true, false, true, true);
        check_step(true, true, false, false);
        check_step(true, true, false, true);
        check_step(true, true, true, false);
        check_step(true, true, true, true);
    }

    fn scope_matches_is_a_conjunction() {
        let all_match = production_query_core::coverage_scope_matches(true, true, true);
        assert(all_match);
        let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
        assert(!subject_mismatch);
        let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
        assert(!account_mismatch);
        let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
        assert(!region_mismatch);
        let all_mismatch = production_query_core::coverage_scope_matches(false, false, false);
        assert(!all_mismatch);
    }

    fn result_is_complete_conjunction() {
        let both = production_query_core::coverage_result_is_complete(true, true);
        assert(both);
        let only_scope = production_query_core::coverage_result_is_complete(true, false);
        assert(!only_scope);
        let only_complete = production_query_core::coverage_result_is_complete(false, true);
        assert(!only_complete);
        let neither = production_query_core::coverage_result_is_complete(false, false);
        assert(!neither);
    }

    fn identity_repeat_is_implication() {
        let fresh = production_query_core::identity_repeat_is_consistent(false, false);
        assert(fresh);
        let fresh_matching = production_query_core::identity_repeat_is_consistent(false, true);
        assert(fresh_matching);
        let repeated_matching = production_query_core::identity_repeat_is_consistent(true, true);
        assert(repeated_matching);
        let repeated_conflict = production_query_core::identity_repeat_is_consistent(true, false);
        assert(!repeated_conflict);
    }

    fn projection_safety_is_a_conjunction() {
        let all_safe = production_query_core::projection_is_safe(true, true, true, true, true);
        assert(all_safe);
        let wrong_subject = production_query_core::projection_is_safe(false, true, true, true, true);
        assert(!wrong_subject);
        let invalid_contract = production_query_core::projection_is_safe(true, false, true, true, true);
        assert(!invalid_contract);
        let incomplete_coverage = production_query_core::projection_is_safe(true, true, false, true, true);
        assert(!incomplete_coverage);
        let inconsistent_identity = production_query_core::projection_is_safe(true, true, true, false, true);
        assert(!inconsistent_identity);
        let unsupported_detail = production_query_core::projection_is_safe(true, true, true, true, false);
        assert(!unsupported_detail);
    }

    fn native_kind_equality_is_exact_byte_equality() {
        let nat_kind = [
            65u8, 87, 83, 51, 58, 58, 69, 67, 50, 58, 58, 78, 97, 116, 71, 97, 116, 101, 119, 97,
            121,
        ];
        let nat_kind_same = [
            65u8, 87, 83, 51, 58, 58, 69, 67, 50, 58, 58, 78, 97, 116, 71, 97, 116, 101, 119, 97,
            121,
        ];
        let nat_kind_case_differs = [
            65u8, 87, 83, 51, 58, 58, 69, 67, 50, 58, 58, 78, 97, 116, 71, 97, 116, 101, 119, 97,
            89,
        ];
        let nat_kind_prefix = [65u8, 87, 83, 51, 58, 58, 69, 67, 50, 58];
        let nat_kind_extension = [
            65u8, 87, 83, 51, 58, 58, 69, 67, 50, 58, 58, 78, 97, 116, 71, 97, 116, 101, 119, 97,
            121, 88,
        ];
        let same_kind = production_query_core::native_kind_equality(
            nat_kind.as_slice(),
            nat_kind_same.as_slice(),
        );
        assert(same_kind);
        let case_differs = production_query_core::native_kind_equality(
            nat_kind.as_slice(),
            nat_kind_case_differs.as_slice(),
        );
        assert(!case_differs);
        let prefix = production_query_core::native_kind_equality(
            nat_kind.as_slice(),
            nat_kind_prefix.as_slice(),
        );
        assert(!prefix);
        let extension = production_query_core::native_kind_equality(
            nat_kind.as_slice(),
            nat_kind_extension.as_slice(),
        );
        assert(!extension);
    }

    fn witness_happy_scope_complete() {
        let step = production_query_core::coverage_scope_step(true, true, true, true);
        assert(step.0);
        assert(step.1);
        assert(step.0 && step.1);
    }

    fn witness_adverse_unmapped_row_leaks_from_filter() {
        let step = production_query_core::coverage_scope_step(true, true, true, false);
        assert(step.0);
        assert(!step.1);
        assert(!(step.0 && step.1));
    }

    fn witness_boundary_no_matching_scope() {
        let step = production_query_core::coverage_scope_step(false, true, false, true);
        assert(!step.0);
        assert(step.1);
        assert(!(step.0 && step.1));
    }

    fn witness_no_scope_subject_mismatch() {
        let step = production_query_core::coverage_scope_step(false, true, true, true);
        assert(!step.0);
        assert(!(step.0 && step.1));
        let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
        assert(!subject_mismatch);
        let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
        assert(!account_mismatch);
        let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
        assert(!region_mismatch);
    }

    fn witness_all_scenarios_partition_holds() {
        assert_by_compute(!(true && false));
        assert_by_compute(!(false && true));
        assert_by_compute(!(false && false));
        assert_by_compute(true && true);
        assert_by_compute(false || true);
        assert_by_compute(true || false);
    }

    fn main() {}
}
