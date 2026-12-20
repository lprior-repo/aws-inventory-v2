#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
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
    assert(scope_matches || (step.0 && step.1) == (has_matching_scope && all_matching_complete));
    assert(!scope_matches || (step.0 && step.1) == (all_matching_complete && scope_complete));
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

fn identity_repeat_classification_is_distinct() {
    let fresh = production_query_core::classify_identity_repeat(false, false);
    assert(fresh == production_query_core::IdentityRepeat::New);
    let fresh_matching = production_query_core::classify_identity_repeat(false, true);
    assert(fresh_matching == production_query_core::IdentityRepeat::New);
    let repeated_matching = production_query_core::classify_identity_repeat(true, true);
    assert(repeated_matching == production_query_core::IdentityRepeat::Duplicate);
    let repeated_conflict = production_query_core::classify_identity_repeat(true, false);
    assert(repeated_conflict == production_query_core::IdentityRepeat::Conflict);
}

fn projection_safety_is_a_conjunction() {
    let all_safe = production_query_core::projection_is_safe(true, true, true, true, true);
    assert(all_safe);
    let wrong_subject = production_query_core::projection_is_safe(false, true, true, true, true);
    assert(!wrong_subject);
    let invalid_contract = production_query_core::projection_is_safe(true, false, true, true, true);
    assert(!invalid_contract);
    let incomplete_coverage = production_query_core::projection_is_safe(
        true,
        true,
        false,
        true,
        true,
    );
    assert(!incomplete_coverage);
    let inconsistent_identity = production_query_core::projection_is_safe(
        true,
        true,
        true,
        false,
        true,
    );
    assert(!inconsistent_identity);
    let unsupported_detail = production_query_core::projection_is_safe(
        true,
        true,
        true,
        true,
        false,
    );
    assert(!unsupported_detail);
}

fn native_kind_equality_is_exact_byte_equality() {
    let nat_kind = [
        65u8,
        87,
        83,
        51,
        58,
        58,
        69,
        67,
        50,
        58,
        58,
        78,
        97,
        116,
        71,
        97,
        116,
        101,
        119,
        97,
        121,
    ];
    let nat_kind_same = [
        65u8,
        87,
        83,
        51,
        58,
        58,
        69,
        67,
        50,
        58,
        58,
        78,
        97,
        116,
        71,
        97,
        116,
        101,
        119,
        97,
        121,
    ];
    let nat_kind_case_differs = [
        65u8,
        87,
        83,
        51,
        58,
        58,
        69,
        67,
        50,
        58,
        58,
        78,
        97,
        116,
        71,
        97,
        116,
        101,
        119,
        97,
        89,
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
    assert(step.0 && !step.1);
    let recomputed = production_query_core::coverage_scope_step(true, true, true, false);
    assert(recomputed.1 == (true && (!true || false)));
}

fn witness_boundary_no_matching_scope() {
    let step = production_query_core::coverage_scope_step(false, true, false, true);
    assert(!step.0);
    assert(step.1);
    assert(step.0 == (false || false));
    assert(step.1 == (true && (!false || true)));
}

fn witness_no_scope_subject_mismatch() {
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
    let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
    let no_scope_subject = production_query_core::coverage_scope_step(
        false,
        true,
        subject_mismatch,
        true,
    );
    let no_scope_account = production_query_core::coverage_scope_step(
        false,
        true,
        account_mismatch,
        true,
    );
    let no_scope_region = production_query_core::coverage_scope_step(
        false,
        true,
        region_mismatch,
        true,
    );
    assert(!subject_mismatch);
    assert(!account_mismatch);
    assert(!region_mismatch);
    assert(!no_scope_subject.0);
    assert(!no_scope_account.0);
    assert(!no_scope_region.0);
    assert(!(no_scope_subject.0 && no_scope_subject.1));
    assert(!(no_scope_account.0 && no_scope_account.1));
    assert(!(no_scope_region.0 && no_scope_region.1));
}

fn witness_all_scenarios_partition_holds() {
    let matching = production_query_core::coverage_scope_matches(true, true, true);
    let complete = production_query_core::coverage_scope_step(true, true, matching, true);
    let incomplete = production_query_core::coverage_scope_step(true, true, matching, false);
    let no_matching_scope = production_query_core::coverage_scope_step(
        false,
        true,
        production_query_core::coverage_scope_matches(false, true, true),
        true,
    );
    assert(complete.0 && complete.1);
    assert(incomplete.0 && !incomplete.1);
    assert(!no_matching_scope.0 && no_matching_scope.1);
    assert(matching);
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    let subject_mismatch_step = production_query_core::coverage_scope_step(
        false,
        true,
        subject_mismatch,
        true,
    );
    assert(!(subject_mismatch_step.0 && subject_mismatch_step.1));
}

fn main() {
}

} // verus!
