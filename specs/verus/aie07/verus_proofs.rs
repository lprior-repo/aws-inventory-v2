#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "../../../crates/assessment/src/evidence/e07/decision.rs"]
mod e07_decision;

#[cfg(inventory_verus)]
verus! {
    proof fn default_rows_are_not_publishable(rule_covered: bool)
        ensures !e07_decision::publishable(true, true, false, rule_covered),
    {
        assert(!e07_decision::publishable_spec(true, true, false, rule_covered));
        assert(!e07_decision::publishable(true, true, false, rule_covered));
    }

    proof fn ineligible_rows_are_not_publishable(rule_covered: bool)
        ensures !e07_decision::publishable(true, true, false, rule_covered),
    {
        assert(!e07_decision::publishable(true, true, false, rule_covered));
    }

    proof fn uncovered_rows_are_not_publishable(eligible: bool)
        ensures !e07_decision::publishable(true, true, eligible, false),
    {
        assert(!e07_decision::publishable(true, true, eligible, false));
    }


    proof fn partial_evidence_is_not_publishable(
        opportunity_verified: bool,
        eligible: bool,
        rule_covered: bool,
    )
        ensures
            !e07_decision::publishable(false, opportunity_verified, eligible, rule_covered),
    {
        assert(!e07_decision::publishable_spec(
            false,
            opportunity_verified,
            eligible,
            rule_covered,
        ));
    }

    proof fn unverified_opportunity_is_not_publishable(
        rule_complete: bool,
        eligible: bool,
        rule_covered: bool,
    )
        ensures
            !e07_decision::publishable(rule_complete, false, eligible, rule_covered),
    {
        assert(!e07_decision::publishable_spec(
            rule_complete,
            false,
            eligible,
            rule_covered,
        ));
    }

    proof fn nonpositive_amounts_are_not_publishable(amount: i128)
        requires amount <= 0,
        ensures !e07_decision::positive_amount(amount),
    {
        assert(!e07_decision::positive_amount_spec(amount));
        assert(!e07_decision::positive_amount(amount));
    }

    proof fn evidence_completeness_requires_no_unknown_scopes_or_skips(
        unknown_scopes: usize,
        rule_skips: usize,
    )
        requires e07_decision::evidence_complete(unknown_scopes, rule_skips),
        ensures unknown_scopes == 0 && rule_skips == 0,
    {
        assert(unknown_scopes == 0);
        assert(rule_skips == 0);
    }

    proof fn executive_order_is_irreflexive(amount: i128)
        ensures !e07_decision::executive_precedes_spec(amount, amount),
    {
        assert(!(amount > amount));
    }

    proof fn executive_order_is_transitive(first: i128, second: i128, third: i128)
        requires
            e07_decision::executive_precedes_spec(first, second),
            e07_decision::executive_precedes_spec(second, third),
        ensures e07_decision::executive_precedes_spec(first, third),
    {
        assert(first > second);
        assert(second > third);
        assert(first > third);
    }

    fn main() {}
}
