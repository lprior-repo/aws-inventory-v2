//! Verus proof obligations for the endpoints query pack (`ailib19`).
//!
//! These exercise the production `decision_core` helpers used by the library
//! admission and projection boundary for `Subject::Endpoints`
//! (`crates/assessment/src/query/library.rs`), with endpoint-native fixture
//! values. Run with:
//! `cargo verus verify -- --no-cheating` (workspace-verified crate) or
//! `verus --no-cheating specs/verus/proofAssessmentAilib19.rs` in the
//! `inventory_verus` configuration.
#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn complete_selected_endpoint_scopes_admit_and_incomplete_scopes_reject() {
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

fn nonmatching_incomplete_endpoint_scope_does_not_change_complete_selection() {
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

fn endpoint_scope_filters_are_a_conjunction() {
    let all_match = production_query_core::coverage_scope_matches(true, true, true);
    assert(all_match);
    let subject_mismatch = production_query_core::coverage_scope_matches(false, true, true);
    assert(!subject_mismatch);
    let account_mismatch = production_query_core::coverage_scope_matches(true, false, true);
    assert(!account_mismatch);
    let region_mismatch = production_query_core::coverage_scope_matches(true, true, false);
    assert(!region_mismatch);
}

fn endpoint_kind_identity_is_exact() {
    let endpoint_kind = [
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
        86,
        80,
        67,
        69,
        110,
        100,
        112,
        111,
        105,
        110,
        116,
    ];
    let same_endpoint_kind = [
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
        86,
        80,
        67,
        69,
        110,
        100,
        112,
        111,
        105,
        110,
        116,
    ];
    let lowercase_endpoint_kind = [
        65u8,
        87,
        83,
        58,
        58,
        101,
        99,
        50,
        58,
        58,
        118,
        112,
        99,
        95,
        101,
        110,
        100,
        112,
        111,
        105,
        110,
        116,
    ];
    let subnet_kind = [
        65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 83, 117, 98, 110, 101, 116,
    ];
    let same_kind = production_query_core::native_kind_equality(
        endpoint_kind.as_slice(),
        same_endpoint_kind.as_slice(),
    );
    let different_kind = production_query_core::native_kind_equality(
        endpoint_kind.as_slice(),
        lowercase_endpoint_kind.as_slice(),
    );
    let subnet_is_not_endpoint = production_query_core::native_kind_equality(
        endpoint_kind.as_slice(),
        subnet_kind.as_slice(),
    );
    assert(same_kind);
    assert(!different_kind);
    assert(!subnet_is_not_endpoint);
    let endpoint_scope = production_query_core::new_coverage_scope(
        endpoint_kind.as_slice(),
        b"111111111111",
        b"us-east-1",
    );
    let subnet_scope = production_query_core::new_coverage_scope(
        subnet_kind.as_slice(),
        b"111111111111",
        b"us-east-1",
    );
    let endpoint_matches = production_query_core::coverage_scope_matches_bytes(
        endpoint_scope,
        endpoint_kind.as_slice(),
        Some(b"111111111111"),
        Some(b"us-east-1"),
    );
    let subnet_matches = production_query_core::coverage_scope_matches_bytes(
        subnet_scope,
        endpoint_kind.as_slice(),
        Some(b"111111111111"),
        Some(b"us-east-1"),
    );
    let endpoint_step = production_query_core::coverage_scope_step_bytes(
        false,
        true,
        endpoint_scope,
        endpoint_kind.as_slice(),
        Some(b"111111111111"),
        Some(b"us-east-1"),
        true,
    );
    let subnet_step = production_query_core::coverage_scope_step_bytes(
        endpoint_step.0,
        endpoint_step.1,
        subnet_scope,
        endpoint_kind.as_slice(),
        Some(b"111111111111"),
        Some(b"us-east-1"),
        false,
    );
    assert(endpoint_matches);
    assert(!subnet_matches);
    assert(subnet_step.0);
    assert(subnet_step.1);
    let subnet_accepted = production_query_core::coverage_scope_result(subnet_step.0, subnet_step.1);
    proof! {
        assert(subnet_accepted == (subnet_step.0 && subnet_step.1));
        assert(subnet_step.0 && subnet_step.1);
        assert(subnet_accepted);
    }
}

fn repeated_endpoint_identity_requires_equal_payload() {
    let new_identity = production_query_core::classify_identity_repeat(false, false);
    let new_identity_with_matching_payload = production_query_core::classify_identity_repeat(
        false,
        true,
    );
    let repeated_matching_payload = production_query_core::classify_identity_repeat(true, true);
    let repeated_conflicting_payload = production_query_core::classify_identity_repeat(true, false);
    assert(new_identity == production_query_core::IdentityRepeat::New);
    assert(new_identity_with_matching_payload == production_query_core::IdentityRepeat::New);
    assert(repeated_matching_payload == production_query_core::IdentityRepeat::Duplicate);
    assert(repeated_conflicting_payload == production_query_core::IdentityRepeat::Conflict);
}

fn endpoint_projection_requires_each_safety_condition() {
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
    let conflicting_repeat = production_query_core::projection_is_safe(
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
    assert(!conflicting_repeat);
    assert(!unsupported_detail);
}

pub fn main() {
}

} // verus!
