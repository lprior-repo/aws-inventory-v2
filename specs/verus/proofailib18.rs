#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn complete_selected_scopes_admit_and_incomplete_scopes_reject() {
    let first = decision_core::coverage_scope_step(false, true, true, true);
    assert(first.0);
    assert(first.1);

    let second = decision_core::coverage_scope_step(first.0, first.1, true, true);
    assert(second.0);
    assert(second.1);
    let accepted = decision_core::coverage_scope_result(second.0, second.1);
    assert(accepted);

    let incomplete = decision_core::coverage_scope_step(false, true, true, false);
    assert(incomplete.0);
    assert(!incomplete.1);
    let incomplete_accepted = decision_core::coverage_scope_result(incomplete.0, incomplete.1);
    assert(!incomplete_accepted);

    let missing = decision_core::coverage_scope_step(false, true, false, false);
    assert(!missing.0);
    assert(missing.1);
    let missing_accepted = decision_core::coverage_scope_result(missing.0, missing.1);
    assert(!missing_accepted);
}

fn nonmatching_incomplete_scope_does_not_change_complete_selection() {
    let complete = decision_core::coverage_scope_step(false, true, true, true);
    let nonmatching = decision_core::coverage_scope_step(complete.0, complete.1, false, false);
    assert(nonmatching.0);
    assert(nonmatching.1);
    let accepted = decision_core::coverage_scope_result(nonmatching.0, nonmatching.1);
    assert(accepted);
}

fn scope_filters_are_a_conjunction() {
    let all_match = decision_core::coverage_scope_matches(true, true, true);
    assert(all_match);
    let subject_mismatch = decision_core::coverage_scope_matches(false, true, true);
    assert(!subject_mismatch);
    let account_mismatch = decision_core::coverage_scope_matches(true, false, true);
    assert(!account_mismatch);
    let region_mismatch = decision_core::coverage_scope_matches(true, true, false);
    assert(!region_mismatch);
}

fn kind_identity_is_exact() {
    let lambda_kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        97,
        109,
        98,
        100,
        97,
        58,
        58,
        70,
        117,
        110,
        99,
        116,
        105,
        111,
        110,
    ];
    let same_lambda_kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        97,
        109,
        98,
        100,
        97,
        58,
        58,
        70,
        117,
        110,
        99,
        116,
        105,
        111,
        110,
    ];
    let lowercase_lambda_kind = [
        65u8,
        87,
        83,
        58,
        58,
        76,
        97,
        109,
        98,
        100,
        97,
        58,
        58,
        102,
        117,
        110,
        99,
        116,
        105,
        111,
        110,
    ];
    let same_kind = decision_core::native_kind_equality(
        lambda_kind.as_slice(),
        same_lambda_kind.as_slice(),
    );
    let different_kind = decision_core::native_kind_equality(
        lambda_kind.as_slice(),
        lowercase_lambda_kind.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
}

fn repeated_identity_requires_equal_payload() {
    let new_identity = decision_core::classify_identity_repeat(false, false);
    let new_identity_with_matching_payload = decision_core::classify_identity_repeat(false, true);
    let repeated_matching_payload = decision_core::classify_identity_repeat(true, true);
    let repeated_conflicting_payload = decision_core::classify_identity_repeat(true, false);
    assert(new_identity == decision_core::IdentityRepeat::New);
    assert(new_identity_with_matching_payload == decision_core::IdentityRepeat::New);
    assert(repeated_matching_payload == decision_core::IdentityRepeat::Duplicate);
    assert(repeated_conflicting_payload == decision_core::IdentityRepeat::Conflict);
    let new_identity_accepted = match new_identity {
        decision_core::IdentityRepeat::New => true,
        decision_core::IdentityRepeat::Duplicate => false,
        decision_core::IdentityRepeat::Conflict => false,
    };
    let new_identity_with_matching_payload_accepted = match new_identity_with_matching_payload {
        decision_core::IdentityRepeat::New => true,
        decision_core::IdentityRepeat::Duplicate => false,
        decision_core::IdentityRepeat::Conflict => false,
    };
    let repeated_matching_payload_accepted = match repeated_matching_payload {
        decision_core::IdentityRepeat::New => false,
        decision_core::IdentityRepeat::Duplicate => true,
        decision_core::IdentityRepeat::Conflict => false,
    };
    let repeated_conflicting_payload_accepted = match repeated_conflicting_payload {
        decision_core::IdentityRepeat::New => false,
        decision_core::IdentityRepeat::Duplicate => false,
        decision_core::IdentityRepeat::Conflict => false,
    };
    assert(new_identity_accepted);
    assert(new_identity_with_matching_payload_accepted);
    assert(repeated_matching_payload_accepted);
    assert(!repeated_conflicting_payload_accepted);
}

fn projection_requires_each_safety_condition() {
    let all_safe = decision_core::projection_is_safe(true, true, true, true, true);
    let wrong_subject = decision_core::projection_is_safe(false, true, true, true, true);
    let invalid_contract = decision_core::projection_is_safe(true, false, true, true, true);
    let incomplete_coverage = decision_core::projection_is_safe(true, true, false, true, true);
    let inconsistent_identity = decision_core::projection_is_safe(true, true, true, false, true);
    let unsupported_detail = decision_core::projection_is_safe(true, true, true, true, false);
    assert(all_safe);
    assert(!wrong_subject);
    assert(!invalid_contract);
    assert(!incomplete_coverage);
    assert(!inconsistent_identity);
    assert(!unsupported_detail);
}

fn main() {
}

} // verus!
