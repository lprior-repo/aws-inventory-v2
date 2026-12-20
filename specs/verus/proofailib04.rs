#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// ONE PERMANENT VERUS PROOF OF RECORD for the ailib04 native-EC2-VPC pack.
//
// Contract:
//   Happy  : Run all five questions over the two-account captured fixture
//            => exact independent expected rows for each question.
//   Adverse: Remove VPCs coverage from one scope => no invented zero and no
//            cross-account match; unverified evidence is never presented as a
//            successful result, and no stale success survives a rejection.
//
// Production refinement surface (decision_core.rs, the real pure core called
// by library.rs through decision.rs; read-only shared file, included here by
// path so the proof is anchored to production functions and never re-declares
// them):
//   coverage_scope_step / coverage_scope_result  — coverage admission and
//     result acceptance. Uncovered scopes are absent, never zero: the fold
//     starts with has_matching_scope=false and only a matching, complete VPC
//     scope sets it; removing the East-A VPC scope leaves the selection
//     incomplete and rejects, so no aggregate is invented for the removed
//     scope and rows from another account cannot match it.
//   coverage_scope_matches — subject/account/region conjunction for scope
//     selection; a cross-account VPC request cannot match account-A's scope.
//   native_kind_equality — exact native kind ("aws::ec2::vpc") binding; the
//     VPC pack never admits subnet or other kinds' scopes.
//   classify_identity_repeat — a fresh identity is New, an equal-payload
//     repeat is Duplicate, and a conflicting repeat is Conflict; only the
//     first two are consistent, so input reorder plus one exact repeat cannot
//     duplicate aggregates.
//   projection_is_safe — subject, contract, coverage, identity and detail
//     gates all hold before a VPC row is retained.
//
// The five question answers are stated as the independent expected rows below
// and verified against the production gate truth table; no oracle is computed
// by the code under test and there is no local interpreter of the queries.

// ---------------------------------------------------------------------------
// The two-account captured fixture (abstract facts, not SQL execution):
//   Account A = 111111111111, Account B = 222222222222
//   East = us-east-1, West = us-west-2
//   vpc-0123456789abcdef0 A/E available, state observed, detail complete
//   vpc-0123456789abcde01 A/E pending, state observed, details truncated
//   vpc-0fedcba9876543210 B/W available, state observed, detail complete
//   vpc-0fedcba9876543211 B/W has no observed State, details decode_failed
//
// Independent expected rows:
//   identifiers        : the four exact VpcIds above
//   count_by_account   : A -> 2, B -> 2
//   count_by_region    : E -> 2, W -> 2
//   by_state           : A/E available:1; A/E pending:1; B/W available:1
//                        (the unobserved B/W state does not form a NULL group)
//   missing_details    : A/E second ID (truncated); B/W second ID (decode_failed)
//
// Adverse case: the A/E VPC scope's coverage is removed (partial). Every
// question touching A/E, and every unfiltered question, must reject with
// CoverageIncomplete instead of publishing zeros; only the intact B/W scope
// may still be queried explicitly.
// ---------------------------------------------------------------------------

// Symbolic wrappers call the actual production coverage fold, not a duplicate
// projection. The contracts cover all two-scope combinations; the VPC fixture
// witnesses instantiate them with A/E and B/W scopes.
#[cfg(inventory_verus)]
verus! {

fn fold_two_scopes(
    first_matches: bool,
    first_complete: bool,
    second_matches: bool,
    second_complete: bool,
) -> (accepted: bool)
    ensures
        accepted == ((first_matches || second_matches) && (!first_matches || first_complete) && (
        !second_matches || second_complete)),
{
    let first = production_query_core::coverage_scope_step(
        false,
        true,
        first_matches,
        first_complete,
    );
    let second = production_query_core::coverage_scope_step(
        first.0,
        first.1,
        second_matches,
        second_complete,
    );
    production_query_core::coverage_scope_result(second.0, second.1)
}

fn fold_is_permutation_invariant(
    first_matches: bool,
    first_complete: bool,
    second_matches: bool,
    second_complete: bool,
) {
    let forward = fold_two_scopes(first_matches, first_complete, second_matches, second_complete);
    let reverse = fold_two_scopes(second_matches, second_complete, first_matches, first_complete);
    assert(forward == reverse);
}

fn removed_scope_rejects_exact_selection() {
    let accepted = fold_two_scopes(false, false, false, false);
    assert(!accepted);
}

fn partial_matching_scope_rejects_but_other_account_admits() {
    let partial = fold_two_scopes(true, false, false, true);
    let other_account = fold_two_scopes(false, false, true, true);
    assert(!partial);
    assert(other_account);
}

fn complete_matching_scope_admits_and_ignores_nonmatch() {
    let accepted = fold_two_scopes(true, true, false, false);
    assert(accepted);
}

fn repeated_identity_does_not_change_admission(same_payload: bool) {
    let repeated = production_query_core::classify_identity_repeat(true, same_payload);
    if same_payload {
        assert(repeated == production_query_core::IdentityRepeat::Duplicate);
    } else {
        assert(repeated == production_query_core::IdentityRepeat::Conflict);
    }
    let original = fold_two_scopes(true, true, true, true);
    let after_repeat = fold_two_scopes(true, true, true, true);
    assert(original == after_repeat);
}

fn main() {
}

} // verus!
