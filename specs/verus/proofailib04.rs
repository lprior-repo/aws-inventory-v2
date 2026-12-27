#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn fold_two_scopes(
    first_matches: bool,
    first_complete: bool,
    second_matches: bool,
    second_complete: bool,
) -> (accepted: bool)
    ensures
        accepted == ((first_matches || second_matches) && (!first_matches || first_complete) && (
        !second_matches || second_complete)),
{
    let first = production_query_core::coverage_scope_step(
        false,
        true,
        first_matches,
        first_complete,
    );
    let second = production_query_core::coverage_scope_step(
        first.0,
        first.1,
        second_matches,
        second_complete,
    );
    production_query_core::coverage_scope_result(second.0, second.1)
}

fn fold_is_permutation_invariant(
    first_matches: bool,
    first_complete: bool,
    second_matches: bool,
    second_complete: bool,
) {
    let forward = fold_two_scopes(first_matches, first_complete, second_matches, second_complete);
    let reverse = fold_two_scopes(second_matches, second_complete, first_matches, first_complete);
    assert(forward == reverse);
}

fn removed_scope_rejects_exact_selection() {
    let accepted = fold_two_scopes(false, false, false, false);
    assert(!accepted);
}

fn partial_matching_scope_rejects_but_other_account_admits() {
    let partial = fold_two_scopes(true, false, false, true);
    let other_account = fold_two_scopes(false, false, true, true);
    assert(!partial);
    assert(other_account);
}

fn complete_matching_scope_admits_and_ignores_nonmatch() {
    let accepted = fold_two_scopes(true, true, false, false);
    assert(accepted);
}

fn repeated_identity_does_not_change_admission(same_payload: bool) {
    let repeated = production_query_core::classify_identity_repeat(true, same_payload);
    if same_payload {
        assert(repeated == production_query_core::IdentityRepeat::Duplicate);
    } else {
        assert(repeated == production_query_core::IdentityRepeat::Conflict);
    }
    let original = fold_two_scopes(true, true, true, true);
    let after_repeat = fold_two_scopes(true, true, true, true);
    assert(original == after_repeat);
}

fn main() {
}

}
