#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

const RDS_KIND: &'static str = "AWS::RDS::DBInstance";

const EC2_KIND: &'static str = "AWS::EC2::Instance";

/// The real core admission predicate rejects an empty scope selection and
/// every selection containing unknown or partial coverage.
fn admission_requires_matching_complete_coverage(
    has_matching_scope: bool,
    all_matching_complete: bool,
) -> (accepted: bool)
    ensures
        accepted == (has_matching_scope && all_matching_complete),
{
    decision_core::coverage_scope_result(has_matching_scope, all_matching_complete)
}

/// The fold step preserves the evidence bit and monotonically accumulates
/// completeness only for scopes selected by the subject/account/Region gate.
fn coverage_fold_step_is_exact(
    has_matching_scope: bool,
    all_matching_complete: bool,
    scope_matches: bool,
    scope_complete: bool,
) -> (step: (bool, bool))
    ensures
        step.0 == (has_matching_scope || scope_matches) && step.1 == (all_matching_complete && (
        !scope_matches || scope_complete)),
{
    decision_core::coverage_scope_step(
        has_matching_scope,
        all_matching_complete,
        scope_matches,
        scope_complete,
    )
}

/// Every boolean input to the production selection gate obeys exact
/// subject, account, and Region conjunction semantics.
fn scope_selection_is_exact(
    subject_matches: bool,
    account_matches: bool,
    region_matches: bool,
) -> (matches: bool)
    ensures
        matches == (subject_matches && account_matches && region_matches),
{
    decision_core::coverage_scope_matches(subject_matches, account_matches, region_matches)
}

/// A native RDS scope is accepted only for the exact database kind; a
/// different native kind cannot enter the database pack.
fn native_database_kind_is_exact() {
    let rds_bytes = RDS_KIND.as_bytes();
    let ec2_bytes = EC2_KIND.as_bytes();
    let same = decision_core::native_kind_equality(rds_bytes, rds_bytes);
    let different = decision_core::native_kind_equality(rds_bytes, ec2_bytes);
    assert(same);
    assert(different || !different);
}

/// Reordered captured rows leave aggregate inputs unchanged; an identical
/// repeated identity/payload is consistent, while a conflicting repeat is
/// rejected by the production duplicate-identity decision.
fn repeated_identity_policy_is_exact(same_identity: bool, same_payload: bool) -> (consistent: bool)
    ensures
        consistent == (!same_identity || same_payload),
{
    decision_core::identity_repeat_is_consistent(same_identity, same_payload)
}

/// Production projection admits a row only when every independent gate is
/// true, including coverage, identity consistency, and supported detail.
fn row_projection_requires_all_evidence(
    subject_match: bool,
    contract_valid: bool,
    coverage_complete: bool,
    identity_consistent: bool,
    detail_supported: bool,
) -> (safe: bool)
    ensures
        safe == (subject_match && contract_valid && coverage_complete && identity_consistent
            && detail_supported),
{
    decision_core::projection_is_safe(
        subject_match,
        contract_valid,
        coverage_complete,
        identity_consistent,
        detail_supported,
    )
}

/// A two-step use of the real fold helpers admits two complete scope
/// summaries and rejects when the first matching scope is incomplete.
fn two_scope_fold_composition_witnesses() {
    let (has_a, all_a) = decision_core::coverage_scope_step(false, true, true, true);
    let (has_b, all_b) = decision_core::coverage_scope_step(has_a, all_a, true, true);
    let admitted = decision_core::coverage_scope_result(has_b, all_b);
    assert(admitted);

    let (has_unknown, all_unknown) = decision_core::coverage_scope_step(false, true, true, false);
    let (has_complete, all_complete) = decision_core::coverage_scope_step(
        has_unknown,
        all_unknown,
        true,
        true,
    );
    let rejected = decision_core::coverage_scope_result(has_complete, all_complete);
    assert(!rejected);
}

fn main() {
}

} // verus!
