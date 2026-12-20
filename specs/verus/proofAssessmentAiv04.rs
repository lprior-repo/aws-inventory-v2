#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/maps/account/decision.rs"]
mod production_decision;

use production_decision::{AccountCoverage, MAX_ACCOUNT_SCOPES};

use vstd::prelude::*;

verus! {

fn production_membership_is_exact_identity(candidate: &str, account: &str) -> (member: bool)
    ensures
        member == (candidate@ == account@),
{
    production_decision::belongs_to_account(candidate, account)
}

fn production_exact_match_members_and_foreign_rejects() -> (out: (bool, bool))
    ensures
        out.0 == true,
        out.1 == false,
{
    let matched = production_decision::belongs_to_account("123456789012", "123456789012");
    let rejected = production_decision::belongs_to_account("999999999999", "123456789012");
    proof {
        reveal_strlit("123456789012");
        reveal_strlit("999999999999");
        assert("123456789012"@[0] == '1');
        assert("999999999999"@[0] == '9');
        assert("123456789012"@ != "999999999999"@);
        assert(rejected == ("999999999999"@ == "123456789012"@));
        assert(!rejected);
    }
    assert(matched);
    (matched, rejected)
}

fn production_scope_bound_is_exact_for_any_input(scopes: usize) -> (admitted: bool)
    ensures
        admitted == (scopes <= MAX_ACCOUNT_SCOPES),
{
    let admitted = production_decision::scopes_admitted(scopes);
    assert(MAX_ACCOUNT_SCOPES == 16_384);
    assert(admitted == (scopes <= 16_384));
    assert(admitted == (scopes <= MAX_ACCOUNT_SCOPES));
    admitted
}

fn production_scope_bound_adjacent_values_are_decisive() -> (out: (bool, bool, bool))
    ensures
        out.0 == true,
        out.1 == false,
        out.2 == true,
{
    (
        production_decision::scopes_admitted(16_384),
        production_decision::scopes_admitted(16_385),
        production_decision::scopes_admitted(0),
    )
}

fn production_complete_empty_account_is_complete() -> (out: (AccountCoverage, bool))
    ensures
        out.0 == AccountCoverage::Complete,
        out.1 == true,
{
    let coverage = production_decision::account_coverage(true, true, true, 0);
    let complete_flag = production_decision::coverage_is_complete(true, true, true, 0);
    assert(coverage == production_decision::account_coverage_spec(true, true, true, 0));
    assert(production_decision::account_coverage_spec(true, true, true, 0)
        == AccountCoverage::Complete);
    assert(complete_flag);
    (coverage, complete_flag)
}

fn production_incomplete_child_carries_incomplete(
    account_complete: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
) -> (out: (AccountCoverage, bool))
    requires
        incomplete_scopes > 0,
    ensures
        out.0 == AccountCoverage::Incomplete,
        out.1 == false,
{
    let coverage = production_decision::account_coverage(
        account_complete,
        true,
        graph_complete,
        incomplete_scopes,
    );
    let complete_flag = production_decision::coverage_is_complete(
        account_complete,
        true,
        graph_complete,
        incomplete_scopes,
    );
    assert(coverage == production_decision::account_coverage_spec(
        account_complete,
        true,
        graph_complete,
        incomplete_scopes,
    ));
    assert(!(account_complete && true && graph_complete && incomplete_scopes == 0));
    assert(production_decision::account_coverage_spec(
        account_complete,
        true,
        graph_complete,
        incomplete_scopes,
    ) == AccountCoverage::Incomplete);
    assert(!complete_flag);
    (coverage, complete_flag)
}

fn production_partial_graph_carries_incomplete(
    account_complete: bool,
    incomplete_scopes: usize,
) -> (coverage: AccountCoverage)
    ensures
        coverage == AccountCoverage::Incomplete,
{
    let coverage = production_decision::account_coverage(
        account_complete,
        true,
        false,
        incomplete_scopes,
    );
    assert(coverage == production_decision::account_coverage_spec(
        account_complete,
        true,
        false,
        incomplete_scopes,
    ));
    assert(!(account_complete && true && false && incomplete_scopes == 0));
    assert(production_decision::account_coverage_spec(
        account_complete,
        true,
        false,
        incomplete_scopes,
    ) == AccountCoverage::Incomplete);
    coverage
}

fn production_unobserved_account_stays_unobserved(
    account_complete: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
) -> (coverage: AccountCoverage)
    ensures
        coverage == AccountCoverage::Unobserved,
{
    let coverage = production_decision::account_coverage(
        account_complete,
        false,
        graph_complete,
        incomplete_scopes,
    );
    assert(coverage == production_decision::account_coverage_spec(
        account_complete,
        false,
        graph_complete,
        incomplete_scopes,
    ));
    assert(production_decision::account_coverage_spec(
        account_complete,
        false,
        graph_complete,
        incomplete_scopes,
    ) == AccountCoverage::Unobserved);
    coverage
}

fn main() {
}

} // verus!
