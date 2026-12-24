#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![forbid(unsafe_code)]
#![allow(dead_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
verus! {

/// Missing or partial selected-scope evidence is rejected by the exact
/// production admission predicate; empty selection cannot become a zero.
fn coverage_admission_rejects_unknown_evidence() {
    let complete = decision_core::coverage_result_is_complete(true, true);
    let partial = decision_core::coverage_result_is_complete(true, false);
    let absent_with_complete_flag = decision_core::coverage_result_is_complete(false, true);
    let absent = decision_core::coverage_result_is_complete(false, false);
    let empty_selection = decision_core::coverage_scope_result(false, true);
    assert(complete);
    assert(!partial);
    assert(!absent_with_complete_flag);
    assert(!absent);
    assert(!empty_selection);
}

/// The production fold step retains prior coverage status and marks an
/// incomplete matching scope, without allowing unrelated scopes to change it.
fn matching_scope_fold_preserves_adverse_status() {
    let complete = decision_core::coverage_scope_step(false, true, true, true);
    assert(complete.0 && complete.1);
    let incomplete = decision_core::coverage_scope_step(complete.0, complete.1, true, false);
    assert(incomplete.0 && !incomplete.1);
    let unrelated = decision_core::coverage_scope_step(incomplete.0, incomplete.1, false, true);
    assert(unrelated.0 && !unrelated.1);
    let accepted = decision_core::coverage_scope_result(unrelated.0, unrelated.1);
    assert(!accepted);
}

/// The production identity rule accepts equal repeated payloads and rejects
/// conflicting repeats, so an ambiguous identity cannot be aggregated.
fn identity_repeat_policy() {
    let matching_repeat = match decision_core::classify_identity_repeat(true, true) {
        decision_core::IdentityRepeat::New => false,
        decision_core::IdentityRepeat::Duplicate => true,
        decision_core::IdentityRepeat::Conflict => false,
    };
    let conflicting_repeat = match decision_core::classify_identity_repeat(true, false) {
        decision_core::IdentityRepeat::New => false,
        decision_core::IdentityRepeat::Duplicate => false,
        decision_core::IdentityRepeat::Conflict => false,
    };
    let distinct_identity = match decision_core::classify_identity_repeat(false, true) {
        decision_core::IdentityRepeat::New => true,
        decision_core::IdentityRepeat::Duplicate => false,
        decision_core::IdentityRepeat::Conflict => false,
    };
    assert(matching_repeat);
    assert(!conflicting_repeat);
    assert(distinct_identity);
}

/// Production row admission requires every subject, contract, coverage,
/// identity, and detail predicate; each independently missing condition fails.
fn projection_row_admission_conjunction() {
    let valid = decision_core::projection_is_safe(true, true, true, true, true);
    let incomplete = decision_core::projection_is_safe(true, true, false, true, true);
    let invalid_contract = decision_core::projection_is_safe(true, false, true, true, true);
    let wrong_subject = decision_core::projection_is_safe(false, true, true, true, true);
    let conflicting_identity = decision_core::projection_is_safe(true, true, true, false, true);
    let missing_detail = decision_core::projection_is_safe(true, true, true, true, false);
    assert(valid);
    assert(!incomplete);
    assert(!invalid_contract);
    assert(!wrong_subject);
    assert(!conflicting_identity);
    assert(!missing_detail);
}

/// The actual native-kind byte comparator accepts the EIP kind and does not
/// confuse it with EC2 instances.
fn native_kind_comparison_is_exact() {
    let eip = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 69, 73, 80];
    let instance = [65u8, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101];
    let exact_kind = decision_core::native_kind_equality(&eip, &eip);
    let other_kind = decision_core::native_kind_equality(&eip, &instance);
    assert(exact_kind);
    assert(!other_kind);
}

fn eip_association_classification() {
    let by_association = decision_core::eip_has_association_evidence(true, false, false);
    let by_instance = decision_core::eip_has_association_evidence(false, true, false);
    let by_interface = decision_core::eip_has_association_evidence(false, false, true);
    let absent = decision_core::eip_has_association_evidence(false, false, false);
    assert(by_association && by_instance && by_interface);
    assert(!absent);
    let linked = match decision_core::eip_association_state(true, false) {
        decision_core::EipAssociationState::Associated => true,
        decision_core::EipAssociationState::Unassociated => false,
        decision_core::EipAssociationState::Unknown => false,
    };
    let unlinked = match decision_core::eip_association_state(false, true) {
        decision_core::EipAssociationState::Associated => false,
        decision_core::EipAssociationState::Unassociated => true,
        decision_core::EipAssociationState::Unknown => false,
    };
    let unknown = match decision_core::eip_association_state(false, false) {
        decision_core::EipAssociationState::Associated => false,
        decision_core::EipAssociationState::Unassociated => false,
        decision_core::EipAssociationState::Unknown => true,
    };
    let both = match decision_core::eip_association_state(true, true) {
        decision_core::EipAssociationState::Associated => true,
        decision_core::EipAssociationState::Unassociated => false,
        decision_core::EipAssociationState::Unknown => false,
    };
    assert(linked);
    assert(both);
    assert(unlinked);
    assert(unknown);
}

fn main() {
}

} // verus!
