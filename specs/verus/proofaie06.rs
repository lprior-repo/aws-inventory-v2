#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/evidence/e06/decision.rs"]
mod e06_decision;

#[cfg(inventory_verus)]
verus! {
    proof fn verify_rule_match_requires_selected_fact(
        check: u8,
        eligibility: u8,
        expected_eligibility: u8,
        status: u8,
    )
        requires
            check <= e06_decision::CHECK_ELIGIBILITY_IS,
            eligibility <= e06_decision::DEFAULT_RESOURCE,
            expected_eligibility <= e06_decision::DEFAULT_RESOURCE,
            status <= e06_decision::UNKNOWN,
        ensures
            e06_decision::check_matches_spec(check, eligibility, expected_eligibility, status)
                ==> e06_decision::selected_spec(status),
    {
        e06_decision::matched_implies_selected(
            e06_decision::check_matches_spec(check, eligibility, expected_eligibility, status),
            check,
            eligibility,
            expected_eligibility,
            status,
        );
    }

    proof fn verify_unknown_fact_never_matches(
        check: u8,
        eligibility: u8,
        expected_eligibility: u8,
    )
        requires
            check <= e06_decision::CHECK_ELIGIBILITY_IS,
            eligibility <= e06_decision::DEFAULT_RESOURCE,
            expected_eligibility <= e06_decision::DEFAULT_RESOURCE,
        ensures
            !e06_decision::check_matches_spec(
                check,
                eligibility,
                expected_eligibility,
                e06_decision::UNKNOWN,
            ),
    {
        assert(!e06_decision::selected_spec(e06_decision::UNKNOWN));
        assert(!e06_decision::check_matches_spec(
            check,
            eligibility,
            expected_eligibility,
            e06_decision::UNKNOWN,
        ));
    }

    proof fn verify_selected_default_rule_uses_authoritative_eligibility(
        eligibility: u8,
        status: u8,
    )
        requires
            eligibility <= e06_decision::DEFAULT_RESOURCE,
            status <= e06_decision::UNKNOWN,
        ensures
            e06_decision::check_matches_spec(
                e06_decision::CHECK_SELECTED_DEFAULT,
                eligibility,
                e06_decision::ELIGIBLE,
                status,
            ) == (eligibility == e06_decision::DEFAULT_RESOURCE
                && status == e06_decision::SELECTED_DEFAULT),
    {
        if eligibility != e06_decision::DEFAULT_RESOURCE
            || status != e06_decision::SELECTED_DEFAULT {
            assert(!e06_decision::check_matches_spec(
                e06_decision::CHECK_SELECTED_DEFAULT,
                eligibility,
                e06_decision::ELIGIBLE,
                status,
            ));
        } else {
            assert(e06_decision::check_matches_spec(
                e06_decision::CHECK_SELECTED_DEFAULT,
                eligibility,
                e06_decision::ELIGIBLE,
                status,
            ));
        }
    }

    proof fn verify_non_selected_states_are_rejected(
        check: u8,
        eligibility: u8,
        expected_eligibility: u8,
    )
        requires
            check <= e06_decision::CHECK_ELIGIBILITY_IS,
            eligibility <= e06_decision::DEFAULT_RESOURCE,
            expected_eligibility <= e06_decision::DEFAULT_RESOURCE,
        ensures
            !e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::HELD),
            !e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::SUPPRESSED),
            !e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::UNKNOWN),
    {
        assert(!e06_decision::selected_spec(e06_decision::HELD));
        assert(!e06_decision::selected_spec(e06_decision::SUPPRESSED));
        assert(!e06_decision::selected_spec(e06_decision::UNKNOWN));
        assert(!e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::HELD));
        assert(!e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::SUPPRESSED));
        assert(!e06_decision::check_matches_spec(check, eligibility, expected_eligibility, e06_decision::UNKNOWN));
    }

    fn main() {}
}
