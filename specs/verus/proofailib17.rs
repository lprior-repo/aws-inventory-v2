#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn complete_selected_scopes_admit_and_incomplete_scopes_reject() {
    let first = production_query_core::coverage_scope_step(false, true, true, true);
    assert(first.0);
    assert(first.1);

    let second = production_query_core::coverage_scope_step(first.0, first.1, true, true);
    assert(second.0);
    assert(second.1);
    let accepted = production_query_core::coverage_scope_result(second.0, second.1);
    assert(accepted);

    let incomplete = production_query_core::coverage_scope_step(false, true, true, false);
    assert(incomplete.0);
    assert(!incomplete.1);
    let incomplete_accepted = production_query_core::coverage_scope_result(
        incomplete.0,
        incomplete.1,
    );
    assert(!incomplete_accepted);

    let missing = production_query_core::coverage_scope_step(false, true, false, false);
    assert(!missing.0);
    assert(missing.1);
    let missing_accepted = production_query_core::coverage_scope_result(missing.0, missing.1);
    assert(!missing_accepted);
}

fn nonmatching_incomplete_scope_does_not_change_complete_selection() {
    let complete = production_query_core::coverage_scope_step(false, true, true, true);
    let nonmatching = production_query_core::coverage_scope_step(
        complete.0,
        complete.1,
        false,
        false,
    );
    assert(nonmatching.0);
    assert(nonmatching.1);
    let accepted = production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1);
    assert(accepted);
}

fn scope_filters_are_a_conjunction() {
    let all_match = production_query_core::coverage_scope_matches(true, true, true);
    assert(all_match);
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    assert(!subject_mismatch);
    let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
    assert(!account_mismatch);
    let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
    assert(!region_mismatch);
}

fn backup_vault_kind_identity_is_exact() {
    let backup_vault_kind = [
        65u8,
        87,
        83,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        86,
        97,
        117,
        108,
        116,
    ];
    let same_backup_vault_kind = [
        65u8,
        87,
        83,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        86,
        97,
        117,
        108,
        116,
    ];
    let lowercase_backup_vault_kind = [
        65u8,
        87,
        83,
        58,
        58,
        66,
        97,
        99,
        107,
        117,
        112,
        58,
        58,
        98,
        97,
        99,
        107,
        117,
        112,
        118,
        97,
        117,
        108,
        116,
    ];
    let same_kind = production_query_core::native_kind_equality(
        backup_vault_kind.as_slice(),
        same_backup_vault_kind.as_slice(),
    );
    let different_kind = production_query_core::native_kind_equality(
        backup_vault_kind.as_slice(),
        lowercase_backup_vault_kind.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
}

fn repeated_identity_requires_equal_payload() {
    let new_identity = production_query_core::identity_repeat_is_consistent(false, false);
    let new_identity_with_matching_payload = production_query_core::identity_repeat_is_consistent(
        false,
        true,
    );
    let repeated_matching_payload = production_query_core::identity_repeat_is_consistent(
        true,
        true,
    );
    let repeated_conflicting_payload = production_query_core::identity_repeat_is_consistent(
        true,
        false,
    );
    assert(new_identity);
    assert(new_identity_with_matching_payload);
    assert(repeated_matching_payload);
    assert(!repeated_conflicting_payload);
}

fn projection_requires_each_safety_condition() {
    let all_safe = production_query_core::projection_is_safe(true, true, true, true, true);
    let wrong_subject = production_query_core::projection_is_safe(false, true, true, true, true);
    let invalid_contract = production_query_core::projection_is_safe(true, false, true, true, true);
    let incomplete_coverage = production_query_core::projection_is_safe(
        true,
        true,
        false,
        true,
        true,
    );
    let inconsistent_identity = production_query_core::projection_is_safe(
        true,
        true,
        true,
        false,
        true,
    );
    let unsupported_detail = production_query_core::projection_is_safe(
        true,
        true,
        true,
        true,
        false,
    );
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
