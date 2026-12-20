#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn load_balancer_catalog_kind_is_exact() {
    let lb = [
        65u8,
        87,
        83,
        58,
        58,
        69,
        108,
        97,
        115,
        116,
        105,
        99,
        76,
        111,
        97,
        100,
        66,
        97,
        108,
        97,
        110,
        99,
        105,
        110,
        103,
        58,
        58,
        76,
        111,
        97,
        100,
        66,
        97,
        108,
        97,
        110,
        99,
        101,
        114,
    ];
    let other_kind = [
        65u8,
        87,
        83,
        58,
        58,
        69,
        67,
        50,
        58,
        58,
        73,
        110,
        115,
        116,
        97,
        110,
        99,
        101,
    ];
    let lowercase_kind = [
        97u8,
        119,
        115,
        58,
        58,
        101,
        108,
        97,
        115,
        116,
        105,
        99,
        108,
        111,
        97,
        100,
        98,
        97,
        108,
        97,
        110,
        99,
        105,
        110,
        103,
        58,
        58,
        108,
        111,
        97,
        100,
        95,
        98,
        97,
        108,
        97,
        110,
        99,
        101,
        114,
    ];
    let identical = production_query_core::native_kind_equality(lb.as_slice(), lb.as_slice());
    let distinct = !production_query_core::native_kind_equality(
        lb.as_slice(),
        other_kind.as_slice(),
    );
    let lowercase = !production_query_core::native_kind_equality(
        lb.as_slice(),
        lowercase_kind.as_slice(),
    );
    assert(identical && distinct && lowercase);
}

fn two_account_three_scope_fixture_admits_complete_selection() {
    let a_east = production_query_core::coverage_scope_matches(true, true, true);
    let b_east = production_query_core::coverage_scope_matches(true, true, true);
    let b_west = production_query_core::coverage_scope_matches(true, true, true);
    let first = production_query_core::coverage_scope_step(false, true, a_east, true);
    let second = production_query_core::coverage_scope_step(first.0, first.1, b_east, true);
    let third = production_query_core::coverage_scope_step(second.0, second.1, b_west, true);
    assert(third.0 && third.1);
    let admitted = production_query_core::coverage_scope_result(third.0, third.1);
    assert(admitted);
}

fn each_supported_account_and_region_selection_is_admitted() {
    let a_scope = production_query_core::coverage_scope_matches(true, true, true);
    let b_scope = production_query_core::coverage_scope_matches(true, true, true);
    let a = production_query_core::coverage_scope_step(false, true, a_scope, true);
    let b_nonmatch = production_query_core::coverage_scope_matches(true, false, true);
    let a_with_other = production_query_core::coverage_scope_step(a.0, a.1, b_nonmatch, true);
    let a_admitted = production_query_core::coverage_scope_result(a_with_other.0, a_with_other.1);
    assert(a_admitted);

    let b = production_query_core::coverage_scope_step(false, true, b_scope, true);
    let a_nonmatch = production_query_core::coverage_scope_matches(true, false, true);
    let b_with_other = production_query_core::coverage_scope_step(b.0, b.1, a_nonmatch, true);
    let b_admitted = production_query_core::coverage_scope_result(b_with_other.0, b_with_other.1);
    assert(b_admitted);
}

fn removed_load_balancer_scope_rejects_without_fabricating_zero() {
    let removed_a = production_query_core::coverage_scope_matches(true, true, true);
    let complete_b = production_query_core::coverage_scope_matches(true, false, true);
    let first = production_query_core::coverage_scope_step(false, true, removed_a, false);
    let second = production_query_core::coverage_scope_step(first.0, first.1, complete_b, true);
    assert(second.0 && !second.1);
    let rejected = production_query_core::coverage_scope_result(second.0, second.1);
    assert(!rejected);

    let no_match = production_query_core::coverage_scope_matches(true, false, true);
    let empty = production_query_core::coverage_scope_step(false, true, no_match, false);
    assert(!empty.0 && empty.1);
    let empty_rejected = production_query_core::coverage_scope_result(empty.0, empty.1);
    assert(!empty_rejected);
}

fn removed_account_cannot_leak_into_a_surviving_account_selection() {
    let removed_a = production_query_core::coverage_scope_matches(true, true, true);
    let complete_b = production_query_core::coverage_scope_matches(true, false, true);
    let first = production_query_core::coverage_scope_step(false, true, removed_a, false);
    let second = production_query_core::coverage_scope_step(first.0, first.1, complete_b, true);
    let leak_rejected = production_query_core::coverage_scope_result(second.0, second.1);
    assert(!leak_rejected);

    let selected_b = production_query_core::coverage_scope_matches(true, true, true);
    let excluded_a = production_query_core::coverage_scope_matches(true, false, true);
    let b = production_query_core::coverage_scope_step(false, true, selected_b, true);
    let after_a = production_query_core::coverage_scope_step(b.0, b.1, excluded_a, false);
    let survivor_admitted = production_query_core::coverage_scope_result(after_a.0, after_a.1);
    assert(survivor_admitted);
}

fn scope_order_does_not_change_complete_admission() {
    let a_then_b = production_query_core::coverage_scope_step(false, true, true, true);
    let a_then_b = production_query_core::coverage_scope_step(a_then_b.0, a_then_b.1, true, true);
    let b_then_a = production_query_core::coverage_scope_step(false, true, true, true);
    let b_then_a = production_query_core::coverage_scope_step(b_then_a.0, b_then_a.1, true, true);
    assert(a_then_b.0 == b_then_a.0);
    assert(a_then_b.1 == b_then_a.1);
    let order_stable = production_query_core::coverage_scope_result(a_then_b.0, a_then_b.1);
    assert(order_stable);
}

fn identity_repeat_is_deduplicable_only_for_matching_payload() {
    let fresh = production_query_core::classify_identity_repeat(false, false);
    let fresh_matching = production_query_core::classify_identity_repeat(false, true);
    let repeated_matching = production_query_core::classify_identity_repeat(true, true);
    let repeated_conflicting = production_query_core::classify_identity_repeat(true, false);
    assert(fresh == production_query_core::IdentityRepeat::New);
    assert(fresh_matching == production_query_core::IdentityRepeat::New);
    assert(repeated_matching == production_query_core::IdentityRepeat::Duplicate);
    assert(repeated_conflicting == production_query_core::IdentityRepeat::Conflict);
}

fn projection_requires_complete_verified_evidence() {
    let complete = production_query_core::projection_is_safe(true, true, true, true, true);
    let missing_coverage = production_query_core::projection_is_safe(true, true, false, true, true);
    let conflicting_identity = production_query_core::projection_is_safe(
        true,
        true,
        true,
        false,
        true,
    );
    assert(complete && !missing_coverage && !conflicting_identity);
}

fn production_admission_composes_kind_coverage_and_identity_checks() {
    let native_kind = [
        97u8,
        119,
        115,
        58,
        58,
        101,
        108,
        97,
        115,
        116,
        105,
        99,
        108,
        111,
        97,
        100,
        98,
        97,
        108,
        97,
        110,
        99,
        105,
        110,
        103,
        58,
        58,
        108,
        111,
        97,
        100,
        95,
        98,
        97,
        108,
        97,
        110,
        99,
        101,
        114,
    ];
    let expected_kind = [
        97u8,
        119,
        115,
        58,
        58,
        101,
        108,
        97,
        115,
        116,
        105,
        99,
        108,
        111,
        97,
        100,
        98,
        97,
        108,
        97,
        110,
        99,
        105,
        110,
        103,
        58,
        58,
        108,
        111,
        97,
        100,
        95,
        98,
        97,
        108,
        97,
        110,
        99,
        101,
        114,
    ];
    let subject_match = production_query_core::native_kind_equality(
        native_kind.as_slice(),
        expected_kind.as_slice(),
    );
    assert(subject_match);
    let a_east = production_query_core::coverage_scope_matches(true, true, true);
    let b_east = production_query_core::coverage_scope_matches(true, true, true);
    let b_west = production_query_core::coverage_scope_matches(true, true, true);
    let first = production_query_core::coverage_scope_step(false, true, a_east, true);
    let second = production_query_core::coverage_scope_step(first.0, first.1, b_east, true);
    let third = production_query_core::coverage_scope_step(second.0, second.1, b_west, true);
    let coverage_complete = production_query_core::coverage_scope_result(third.0, third.1);
    let repeated_payload = production_query_core::classify_identity_repeat(true, true);
    let repeated_payload_matches = match repeated_payload {
        production_query_core::IdentityRepeat::New => true,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    assert(repeated_payload == production_query_core::IdentityRepeat::Duplicate);
    assert(repeated_payload_matches);
    let admitted = production_query_core::projection_is_safe(
        subject_match,
        true,
        coverage_complete,
        repeated_payload_matches,
        true,
    );
    assert(admitted);

    let conflicting_payload = production_query_core::classify_identity_repeat(true, false);
    let conflicting_payload_matches = match conflicting_payload {
        production_query_core::IdentityRepeat::New => true,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    let rejected_conflict = production_query_core::projection_is_safe(
        subject_match,
        true,
        coverage_complete,
        conflicting_payload_matches,
        true,
    );
    assert(conflicting_payload == production_query_core::IdentityRepeat::Conflict);
    assert(!conflicting_payload_matches && !rejected_conflict);

    let incomplete = production_query_core::coverage_scope_step(second.0, second.1, b_west, false);
    let incomplete_coverage = production_query_core::coverage_scope_result(
        incomplete.0,
        incomplete.1,
    );
    let rejected_incomplete = production_query_core::projection_is_safe(
        subject_match,
        true,
        incomplete_coverage,
        repeated_payload_matches,
        true,
    );
    assert(!incomplete_coverage && !rejected_incomplete);
}

fn main() {
}

} // verus!
