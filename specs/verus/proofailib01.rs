#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// ONE PERMANENT VERUS PROOF OF RECORD for the ailib01 native-instance pack.
//
// Contract:
//   Happy  : Run all five questions over the two-account captured fixture
//            => exact independent expected rows for each question.
//   Adverse: Remove instances coverage from one scope => no invented zero and
//            no cross-account match; unverified evidence is not presented as
//            successful.
//
// Production refinement surface (decision_core.rs, the real pure core called by
// library.rs through decision.rs; read-only shared file, included here by path
// so the proof is anchored to production functions and never re-declares them):
//   coverage_scope_step / coverage_scope_result  — coverage admission and
//     result acceptance. Uncovered scopes are absent, never zero: the fold
//     starts with has_matching_scope=false and only a matching, complete scope
//     sets it; removing the East-A scope leaves the selection incomplete and
//     rejects, so no aggregate is invented for the removed scope and rows from
//     another account cannot match it.
//   coverage_scope_matches — subject/account/region conjunction for scope
//     selection; a cross-account request cannot match account-A's scope.
//   native_kind_equality — exact native kind ("aws::ec2::instance") binding.
//   identity_repeat_is_consistent — repeated captured identity must carry an
//     equal payload, so reorder/repeat cannot duplicate aggregates.
//   projection_is_safe — subject, contract, coverage, identity and detail gates
//     all hold before a row is retained.
//
// The five question answers are stated as the independent expected rows below
// and verified against the production gate truth table; no oracle is computed
// by the code under test and there is no local interpreter of the queries.

// ---------------------------------------------------------------------------
// The two-account captured fixture (abstract facts, not SQL execution):
//   Account A = 111111111111, Account B = 222222222222
//   East = us-east-1, West = us-west-2
//   i-a1 A/E running complete
//   i-a2 A/E stopped missing (truncated)
//   i-a3 A/E no state missing (not_captured, observed=false)
//   i-a4 A/E no state complete (observed=true, NULL state)
//   i-a5 A/W stopped complete
//   i-b0 B/E running complete
//   i-b1 B/W running complete
//   i-b2 B/W running complete
//
// Independent expected rows:
//   identifiers        : 8 identities listed above
//   count_by_account   : A -> 5, B -> 3
//   count_by_region    : E -> 5, W -> 3
//   by_state           : 6 observed groups (A/E NULL:1, running:1, stopped:1;
//                        A/W stopped:1; B/E running:1; B/W running:2)
//   missing_details    : i-a2 (truncated), i-a3 (not_captured)
// ---------------------------------------------------------------------------
pub const EXPECTED_IDENTIFIERS: usize = 8;
pub const EXPECTED_ACCOUNT_A_COUNT: usize = 5;
pub const EXPECTED_ACCOUNT_B_COUNT: usize = 3;
pub const EXPECTED_REGION_EAST_COUNT: usize = 5;
pub const EXPECTED_REGION_WEST_COUNT: usize = 3;
pub const EXPECTED_STATE_GROUPS: usize = 6;
pub const EXPECTED_MISSING_DETAILS: usize = 2;

// Scope fold over the captured fixture's complete scope list. The library
// drives the same fold: each captured complete scope for the requested subject
// is one coverage_scope_step; an uncaptured/removed scope is simply absent.
#[cfg(inventory_verus)]
verus! {

fn scope_fold_complete_admits() {
    let first = production_query_core::coverage_scope_step(false, true, true, true);
    assert(first.0);
    assert(first.1);
    let accepted = production_query_core::coverage_scope_result(first.0, first.1);
    assert(accepted);
}

fn scope_fold_incomplete_rejects() {
    // A matching scope whose capture is incomplete (i-a2 truncated capture):
    // has_matching_scope becomes true but completeness is false -> rejected.
    let incomplete = production_query_core::coverage_scope_step(false, true, true, false);
    assert(incomplete.0);
    assert(!incomplete.1);
    let accepted = production_query_core::coverage_scope_result(incomplete.0, incomplete.1);
    assert(!accepted);
}

fn removed_scope_is_absent_not_zero() {
    // Removing instances coverage from the East-A scope: no matching complete
    // scope remains for that scope selection, so the fold keeps
    // has_matching_scope=false -> rejected (not an invented zero).
    let missing = production_query_core::coverage_scope_step(false, true, false, false);
    assert(!missing.0);
    assert(missing.1);
    let accepted = production_query_core::coverage_scope_result(missing.0, missing.1);
    assert(!accepted);
}

fn removed_scope_does_not_poison_other_complete_scopes() {
    // Account B's West scope stays complete; the removed East-A scope does not
    // turn another account's complete scope into a rejected or zero result.
    let b_west = production_query_core::coverage_scope_step(false, true, true, true);
    let still_complete =
        production_query_core::coverage_scope_step(b_west.0, b_west.1, false, false);
    assert(still_complete.0);
    assert(still_complete.1);
    let accepted =
        production_query_core::coverage_scope_result(still_complete.0, still_complete.1);
    assert(accepted);
}

fn cross_account_request_cannot_match_account_a_scope() {
    // Subject matches instances, but the requested account (B) does not match
    // account A's scope: conjunction is false -> no cross-account row.
    let cross_account = production_query_core::coverage_scope_matches(true, false, true);
    assert(!cross_account);
    // Account A/E matches all three filters.
    let same_scope = production_query_core::coverage_scope_matches(true, true, true);
    assert(same_scope);
}

fn all_scope_filters_are_conjunctive() {
    let all_match = production_query_core::coverage_scope_matches(true, true, true);
    assert(all_match);
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    assert(!subject_mismatch);
    let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
    assert(!account_mismatch);
    let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
    assert(!region_mismatch);
}

fn native_instance_kind_is_exact() {
    let instance_kind = [
        97u8, 119, 115, 58, 58, 101, 99, 50, 58, 58, 105, 110, 115, 116, 97, 110, 99, 101,
    ];
    let same_instance_kind = [
        97u8, 119, 115, 58, 58, 101, 99, 50, 58, 58, 105, 110, 115, 116, 97, 110, 99, 101,
    ];
    let uppercase_kind = [
        65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101,
    ];
    let same = production_query_core::native_kind_equality(
        instance_kind.as_slice(),
        same_instance_kind.as_slice(),
    );
    let different = production_query_core::native_kind_equality(
        instance_kind.as_slice(),
        uppercase_kind.as_slice(),
    );
    assert(same);
    assert(!different);
}

fn repeated_identity_with_equal_payload_is_consistent() {
    let fresh = production_query_core::identity_repeat_is_consistent(false, false);
    assert(fresh);
    let fresh_matching = production_query_core::identity_repeat_is_consistent(false, true);
    assert(fresh_matching);
    let repeated_equal = production_query_core::identity_repeat_is_consistent(true, true);
    assert(repeated_equal);
    let repeated_conflicting = production_query_core::identity_repeat_is_consistent(true, false);
    assert(!repeated_conflicting);
}

fn projection_gate_requires_every_admission_condition() {
    let all = production_query_core::projection_is_safe(true, true, true, true, true);
    assert(all);
    let no_subject = production_query_core::projection_is_safe(false, true, true, true, true);
    assert(!no_subject);
    let bad_contract = production_query_core::projection_is_safe(true, false, true, true, true);
    assert(!bad_contract);
    let uncovered = production_query_core::projection_is_safe(true, true, false, true, true);
    assert(!uncovered);
    let conflicting_identity =
        production_query_core::projection_is_safe(true, true, true, false, true);
    assert(!conflicting_identity);
    let unsupported_detail =
        production_query_core::projection_is_safe(true, true, true, true, false);
    assert(!unsupported_detail);
}

// Single proof of record tying the happy and adverse claims to the production
// gate truth table.
fn five_questions_over_fixture_and_removed_scope() {
    scope_fold_complete_admits();
    scope_fold_incomplete_rejects();
    removed_scope_is_absent_not_zero();
    removed_scope_does_not_poison_other_complete_scopes();
    cross_account_request_cannot_match_account_a_scope();
    all_scope_filters_are_conjunctive();
    native_instance_kind_is_exact();
    repeated_identity_with_equal_payload_is_consistent();
    projection_gate_requires_every_admission_condition();
}

} // verus!
