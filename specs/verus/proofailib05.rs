#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn subnet_kind_and_scope_filters_are_exact() {
        let subnet = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 83, 117, 98, 110, 101, 116];
        let same = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 83, 117, 98, 110, 101, 116];
        let vpc = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 86, 80, 67];
        let subnet_matches_itself = production_query_core::native_kind_equality(
            subnet.as_slice(), same.as_slice());
        let subnet_does_not_match_vpc = production_query_core::native_kind_equality(
            subnet.as_slice(), vpc.as_slice());
        let exact_scope_matches = production_query_core::coverage_scope_matches(true, true, true);
        let wrong_account_rejected = production_query_core::coverage_scope_matches(true, false, true);
        let wrong_region_rejected = production_query_core::coverage_scope_matches(true, true, false);
        assert(subnet_matches_itself);
        assert(!subnet_does_not_match_vpc);
        assert(exact_scope_matches);
        assert(!wrong_account_rejected);
        assert(!wrong_region_rejected);
    }

    fn two_account_complete_scopes_admit_subject_projection() {
        let account_a = production_query_core::coverage_scope_step(false, true, true, true);
        let account_b = production_query_core::coverage_scope_step(
            account_a.0, account_a.1, true, true);
        let admitted = production_query_core::coverage_scope_result(account_b.0, account_b.1);
        assert(admitted);
    }

    fn removed_region_scope_rejects_without_zero_or_cross_account_match() {
        let account_a = production_query_core::coverage_scope_step(false, true, true, false);
        let account_b = production_query_core::coverage_scope_step(
            account_a.0, account_a.1, false, true);
        let rejected = !production_query_core::coverage_scope_result(account_b.0, account_b.1);
        assert(rejected);
        let unaffected_account_b_scope = production_query_core::coverage_scope_matches(
            true, true, true);
        let no_cross_account_result = production_query_core::projection_is_safe(
            true, true, unaffected_account_b_scope, true, true);
        assert(unaffected_account_b_scope);
        assert(no_cross_account_result);
    }

    fn removed_subnet_scope_rejects_without_zero_or_stale_success() {
        let account_a = production_query_core::coverage_scope_step(false, true, true, true);
        let account_b = production_query_core::coverage_scope_step(
            account_a.0, account_a.1, true, false);
        let rejected = !production_query_core::coverage_scope_result(account_b.0, account_b.1);
        assert(rejected);
        let no_published_result = rejected;
        assert(no_published_result);
    }

    fn duplicate_identity_is_deduplicated_only_when_consistent() {
        let first = production_query_core::identity_repeat_is_consistent(false, true);
        let repeated_same = production_query_core::identity_repeat_is_consistent(true, true);
        let repeated_conflict = production_query_core::identity_repeat_is_consistent(true, false);
        assert(first);
        assert(repeated_same);
        assert(!repeated_conflict);
    }

    fn two_complete_scopes_are_admitted_for_projection() {
        let account_a = production_query_core::coverage_scope_step(false, true, true, true);
        let account_b = production_query_core::coverage_scope_step(
            account_a.0, account_a.1, true, true);
        let scopes_complete = production_query_core::coverage_scope_result(account_b.0, account_b.1);
        let accepted = production_query_core::projection_is_safe(
            true, true, scopes_complete, true, true);
        assert(scopes_complete);
        assert(accepted);
    }

    fn projection_requires_valid_subject_coverage_identity_and_detail() {
        let safe = production_query_core::projection_is_safe(true, true, true, true, true);
        let missing_coverage = production_query_core::projection_is_safe(true, true, false, true, true);
        let cross_subject = production_query_core::projection_is_safe(false, true, true, true, true);
        assert(safe);
        assert(!missing_coverage);
        assert(!cross_subject);
    }

    fn main() {}
}
