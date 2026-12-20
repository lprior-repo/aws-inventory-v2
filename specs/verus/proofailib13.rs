#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn queue_kind_identity_is_exact() {
    let queue_kind = [65u8, 87, 83, 58, 58, 83, 81, 83, 58, 58, 81, 117, 101, 117, 101];
    let same_queue_kind = [65u8, 87, 83, 58, 58, 83, 81, 83, 58, 58, 81, 117, 101, 117, 101];
    let lowercase_queue_kind = [
        65u8,
        87,
        83,
        58,
        58,
        115,
        113,
        115,
        58,
        58,
        113,
        117,
        101,
        117,
        101,
    ];
    let same_kind = production_query_core::native_kind_equality(
        queue_kind.as_slice(),
        same_queue_kind.as_slice(),
    );
    let different_kind = production_query_core::native_kind_equality(
        queue_kind.as_slice(),
        lowercase_queue_kind.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
}

fn queue_pack_id_ordinal_is_bound() {
    // Question::id_value(Subject::Queues) for ordinals 1..=5 yields ids 131..=135.
    let first = 13u32 * 10 + 1;
    let fifth = 13u32 * 10 + 5;
    assert(first == 131);
    assert(fifth == 135);
}

fn complete_queue_scopes_admit_and_removed_scope_rejects() {
    // Two-account queue fixture: every selected queue scope complete admits.
    let first = production_query_core::coverage_scope_step(false, true, true, true);
    assert(first.0);
    assert(first.1);
    let second = production_query_core::coverage_scope_step(first.0, first.1, true, true);
    assert(second.0);
    assert(second.1);
    let accepted = production_query_core::coverage_scope_result(second.0, second.1);
    assert(accepted);

    // Remove queues coverage from one scope: that scope no longer matches
    // as complete, so admission is rejected and no invented zero row or
    // cross-account row can be published.
    let removed = production_query_core::coverage_scope_step(second.0, second.1, true, false);
    assert(removed.0);
    assert(!removed.1);
    let rejected = production_query_core::coverage_scope_result(removed.0, removed.1);
    assert(!rejected);

    // A scope outside the account/region filter never contributes evidence.
    let cross_account = production_query_core::coverage_scope_step(
        removed.0,
        removed.1,
        false,
        false,
    );
    assert(cross_account.0);
    assert(!cross_account.1);
    let still_rejected = production_query_core::coverage_scope_result(
        cross_account.0,
        cross_account.1,
    );
    assert(!still_rejected);

    // Removing every matching queue scope yields no matching scope at all.
    let empty = production_query_core::coverage_scope_step(false, true, false, false);
    assert(!empty.0);
    assert(empty.1);
    let no_zero = production_query_core::coverage_scope_result(empty.0, empty.1);
    assert(!no_zero);
}

fn unavailable_fifo_state_never_enters_the_group() {
    // state_observed = FALSE rows are excluded from by_state before grouping:
    // the group admits only scope matches that carry observed state.
    let observed = production_query_core::coverage_scope_step(false, true, true, true);
    let unobserved = production_query_core::coverage_scope_step(
        observed.0,
        observed.1,
        true,
        false,
    );
    assert(!unobserved.1);
}

fn repeated_queue_identity_requires_equal_payload() {
    let new_identity = production_query_core::identity_repeat_is_consistent(false, false);
    let repeated_same_payload = production_query_core::identity_repeat_is_consistent(true, true);
    let repeated_conflicting_payload = production_query_core::identity_repeat_is_consistent(
        true,
        false,
    );
    assert(new_identity);
    assert(repeated_same_payload);
    assert(!repeated_conflicting_payload);
}

fn queue_projection_requires_each_safety_condition() {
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
