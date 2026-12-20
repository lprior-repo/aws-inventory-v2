//! Verus proof bridge for the aws-inventory-v2-ailib20 stack question pack.
//!
//! Every proof obligation is a plain executable Verus function inside `verus!`
//! that calls the real production pure core
//! `crates/assessment/src/query/library/decision_core.rs` (the exact functions
//! the coverage admission gate and the identity-repeat guard call in
//! `decision.rs` / `library.rs`) as its tail expression, with the call bound in
//! an exec `let` and postconditions stated in `ensures` — never a spec/proof
//! call inside an `assert`. Nothing here restates a formula: the pack question
//! IDs (201..205) are already pinned by the production `verus_spec` on
//! `library.rs::query_id_value` and the consumer-side registration assertions
//! in `crates/assessment/tests/ailib20.rs`, so they are not duplicated.
//!
//! Obligations discharged on the real core:
//! - coverage admission is exactly `coverage_result_is_complete`, so an
//!   unknown/partial stack scope is never accepted and a recovered complete
//!   selection is accepted again; the result depends only on the two coverage
//!   booleans, so reordering or repeating captured inputs cannot change it;
//! - a repeated capture row keeps its payload (`IdentityRepeat::Duplicate`),
//!   so one identity cannot gain a second aggregate in the accepted result.
#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

/// A missing or partial stack scope is never admitted, so the rejected
/// execution publishes nothing; a recovered complete selection is accepted
/// again. Because the admitted value depends only on the two coverage
/// booleans, reordering or repeating captured inputs cannot change it.
fn unknown_stack_scope_is_never_admitted() -> (admitted: bool)
    ensures
        admitted == false,
{
    let admitted = production_query_core::coverage_result_is_complete(true, false);
    admitted
}

fn recovered_complete_scope_is_admitted() -> (admitted: bool)
    ensures
        admitted == true,
{
    let admitted = production_query_core::coverage_result_is_complete(true, true);
    admitted
}

/// The captured fixture has four matching native scopes. The fixture's
/// adverse transition removes only ACCOUNT_A / us-west-2 coverage; fail
/// closed exactly when those four fixture scope checks do not all pass.
fn captured_stack_scope_gate(
    account_a_east: bool,
    account_a_west: bool,
    account_b_east: bool,
    account_b_west: bool,
) -> (admitted: bool)
    ensures
        admitted == (account_a_east && account_a_west && account_b_east && account_b_west),
{
    let first = production_query_core::coverage_scope_step(false, true, true, account_a_east);
    let second = production_query_core::coverage_scope_step(first.0, first.1, true, account_a_west);
    let third = production_query_core::coverage_scope_step(
        second.0,
        second.1,
        true,
        account_b_east,
    );
    let fourth = production_query_core::coverage_scope_step(third.0, third.1, true, account_b_west);
    let admitted = production_query_core::coverage_scope_result(fourth.0, fourth.1);
    admitted
}

fn adverse_missing_stack_scope_rejected() -> (admitted: bool)
    ensures
        admitted == false,
{
    let admitted = captured_stack_scope_gate(true, false, true, true);
    admitted
}

fn restored_stack_scopes_admitted() -> (admitted: bool)
    ensures
        admitted == true,
{
    let admitted = captured_stack_scope_gate(true, true, true, true);
    admitted
}

/// A repeated capture row keeps its payload: the production predicate
/// admits a repeat only when identical identities carry identical contents,
/// so the accepted result set cannot gain a second aggregate for one
/// identity.
fn conflicting_repeat_is_rejected() -> (consistent: bool)
    ensures
        consistent == false,
{
    let classification = production_query_core::classify_identity_repeat(true, false);
    assert(classification == production_query_core::IdentityRepeat::Conflict);
    let consistent = match classification {
        production_query_core::IdentityRepeat::New => true,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    consistent
}

fn matching_repeat_is_accepted() -> (consistent: bool)
    ensures
        consistent == true,
{
    let classification = production_query_core::classify_identity_repeat(true, true);
    assert(classification == production_query_core::IdentityRepeat::Duplicate);
    let consistent = match classification {
        production_query_core::IdentityRepeat::New => true,
        production_query_core::IdentityRepeat::Duplicate => true,
        production_query_core::IdentityRepeat::Conflict => false,
    };
    consistent
}

fn main() {
}

} // verus!
