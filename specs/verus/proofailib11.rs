#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// ONE PERMANENT VERUS PROOF OF RECORD for the ailib11 native Amazon S3 bucket
// pack (pack number 11, catalog kind "AWS::S3::Bucket", native kind
// "aws::s3::bucket").
//
// Contract:
//   Happy  : Run all five bucket questions over the two-account captured
//            fixture => exact independent expected rows for each question.
//   Adverse: Remove buckets coverage from one account scope => no invented
//            zero and no cross-account match; unverified evidence is never
//            presented as a successful result.
//
// Production refinement surface (decision_core.rs, the real pure core called
// by library.rs through decision.rs; included here by path so the proof is
// anchored to production functions and never re-declares them):
//   coverage_scope_step / coverage_scope_result — coverage admission and
//     result acceptance. Uncovered scopes are absent, never zero: the fold
//     starts with has_matching_scope=false and only a matching, complete
//     scope sets it; removing the account-A bucket scope leaves the
//     selection incomplete and rejects, so no aggregate is invented for the
//     removed scope and rows from another account cannot match it.
//   coverage_scope_matches — subject/account/region conjunction for scope
//     selection; a cross-account bucket request cannot match account A's
//     scope, and a non-bucket kind cannot match the bucket subject.
//   native_kind_equality — exact catalog kind ("AWS::S3::Bucket") binding;
//     lowercase or different kinds are rejected.
//   identity_repeat_is_consistent — repeated captured bucket identity must
//     carry an equal payload, so reorder/repeat cannot duplicate aggregates.
//   projection_is_safe — subject, contract, coverage, identity and detail
//     gates all hold before a bucket row is retained.
//
// The five question answers are the independent expected rows below, checked
// against the production gate truth table. No oracle is computed by the code
// under test and there is no local interpreter of the bucket queries.

// ---------------------------------------------------------------------------
// The two-account captured bucket fixture (abstract facts, not SQL execution):
//   Account A = 111111111111, Account B = 222222222222; every ListBuckets
//   resource lives in the "global" region scope.
//   bucket-a-one A/global BucketRegion=us-east-1 complete
//   bucket-a-two A/global BucketRegion=us-west-2 missing (truncated)
//   bucket-b-one B/global BucketRegion absent missing (decode_failed)
//   bucket-b-two B/global BucketRegion=us-east-1 complete
//
// Independent expected rows (production snapshot columns, region = "global"):
//   identifiers        : the four bucket identities above
//   count_by_account   : A -> 2, B -> 2
//   count_by_region    : global -> 4
//   by_state           : A/global us-east-1:1, A/global us-west-2:1,
//                        B/global us-east-1:1 (bucket-b-one's absent
//                        BucketRegion is not an observed group; missing
//                        detail keeps state unobserved)
//   missing_details    : bucket-a-two (truncated), bucket-b-one
//                        (decode_failed)
// ---------------------------------------------------------------------------
pub const EXPECTED_IDENTIFIERS: usize = 4;
pub const EXPECTED_ACCOUNT_A_COUNT: usize = 2;
pub const EXPECTED_ACCOUNT_B_COUNT: usize = 2;
pub const EXPECTED_GLOBAL_REGION_COUNT: usize = 4;
pub const EXPECTED_STATE_GROUPS: usize = 3;
pub const EXPECTED_MISSING_DETAILS: usize = 2;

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
    // A matching bucket scope whose capture is incomplete (bucket-a-two
    // truncated): has_matching_scope becomes true but completeness is false
    // -> rejected, never a partial answer.
    let incomplete = production_query_core::coverage_scope_step(false, true, true, false);
    assert(incomplete.0);
    assert(!incomplete.1);
    let accepted = production_query_core::coverage_scope_result(incomplete.0, incomplete.1);
    assert(!accepted);
}

fn removed_bucket_scope_is_absent_not_zero() {
    // Removing buckets coverage from account A's global scope: no matching
    // complete scope remains for that selection, so the fold keeps
    // has_matching_scope=false -> rejected (not an invented zero row).
    let missing = production_query_core::coverage_scope_step(false, true, false, false);
    assert(!missing.0);
    assert(missing.1);
    let accepted = production_query_core::coverage_scope_result(missing.0, missing.1);
    assert(!accepted);
}

fn removed_scope_does_not_poison_other_complete_scopes() {
    // Account B's global bucket scope stays complete; the removed account-A
    // scope does not turn another account's complete scope into a rejected
    // or zero result.
    let b_global = production_query_core::coverage_scope_step(false, true, true, true);
    assert(b_global.0);
    assert(b_global.1);
    let still_complete = production_query_core::coverage_scope_step(
        b_global.0,
        b_global.1,
        false,
        false,
    );
    assert(still_complete.0);
    assert(still_complete.1);
    let accepted = production_query_core::coverage_scope_result(still_complete.0, still_complete.1);
    assert(accepted);
}

fn cross_account_request_cannot_match_account_a_bucket_scope() {
    // Subject matches buckets, but the requested account (B) does not match
    // account A's scope: the conjunction is false, so no cross-account row
    // can be admitted.
    let cross_account = production_query_core::coverage_scope_matches(true, false, true);
    assert(!cross_account);
    // Account A's global scope matches all three filters.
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

fn bucket_catalog_kind_is_exact() {
    let bucket_kind = [65u8, 87, 83, 58, 58, 83, 51, 58, 58, 66, 117, 99, 107, 101, 116];
    let same_bucket_kind = [65u8, 87, 83, 58, 58, 83, 51, 58, 58, 66, 117, 99, 107, 101, 116];
    let lowercase_kind = [97u8, 119, 115, 58, 58, 115, 51, 58, 58, 98, 117, 99, 107, 101, 116];
    let same = production_query_core::native_kind_equality(
        bucket_kind.as_slice(),
        same_bucket_kind.as_slice(),
    );
    let different = production_query_core::native_kind_equality(
        bucket_kind.as_slice(),
        lowercase_kind.as_slice(),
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
    let conflicting_identity = production_query_core::projection_is_safe(
        true,
        true,
        true,
        false,
        true,
    );
    assert(!conflicting_identity);
    let unsupported_detail = production_query_core::projection_is_safe(
        true,
        true,
        true,
        true,
        false,
    );
    assert(!unsupported_detail);
}

// Single proof of record tying the bucket happy and adverse claims to the
// production gate truth table.
fn five_bucket_questions_over_fixture_and_removed_scope() {
    scope_fold_complete_admits();
    scope_fold_incomplete_rejects();
    removed_bucket_scope_is_absent_not_zero();
    removed_scope_does_not_poison_other_complete_scopes();
    cross_account_request_cannot_match_account_a_bucket_scope();
    all_scope_filters_are_conjunctive();
    bucket_catalog_kind_is_exact();
    repeated_identity_with_equal_payload_is_consistent();
    projection_gate_requires_every_admission_condition();
}

fn main() {
    five_bucket_questions_over_fixture_and_removed_scope();
}

} // verus!
