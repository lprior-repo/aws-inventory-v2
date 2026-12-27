#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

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

}
