#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/evidence_types.rs"]
mod evidence_types;
#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/evidence/e06/decision.rs"]
mod e06_decision;

#[cfg(inventory_verus)]
verus! {
    proof fn verify_rule_match_requires_selected_fact(
        check: evidence_types::RuleCheck,
        eligibility: evidence_types::ResourceEligibility,
        status: evidence_types::FindingStatus,
    )
        ensures
            e06_decision::check_matches_spec(check, eligibility, status)
                ==> status == evidence_types::FindingStatus::SelectedEligible
                    || status == evidence_types::FindingStatus::SelectedDefault,
    {
        assert(e06_decision::check_matches_spec(check, eligibility, status)
            ==> status == evidence_types::FindingStatus::SelectedEligible
                || status == evidence_types::FindingStatus::SelectedDefault);
    }

    proof fn verify_non_selected_states_never_match(
        check: evidence_types::RuleCheck,
        eligibility: evidence_types::ResourceEligibility,
    )
        ensures
            !e06_decision::check_matches_spec(check, eligibility, evidence_types::FindingStatus::Held),
            !e06_decision::check_matches_spec(check, eligibility, evidence_types::FindingStatus::Suppressed),
            !e06_decision::check_matches_spec(check, eligibility, evidence_types::FindingStatus::Unknown),
    {
        assert(!e06_decision::check_matches_spec(
            check,
            eligibility,
            evidence_types::FindingStatus::Held,
        ));
        assert(!e06_decision::check_matches_spec(
            check,
            eligibility,
            evidence_types::FindingStatus::Suppressed,
        ));
        assert(!e06_decision::check_matches_spec(
            check,
            eligibility,
            evidence_types::FindingStatus::Unknown,
        ));
    }

    proof fn verify_selected_fact_matches_any_selected(
        eligibility: evidence_types::ResourceEligibility,
        status: evidence_types::FindingStatus,
    )
        requires
            status == evidence_types::FindingStatus::SelectedEligible
                || status == evidence_types::FindingStatus::SelectedDefault,
        ensures
            e06_decision::check_matches_spec(
                evidence_types::RuleCheck::AnySelected,
                eligibility,
                status,
            ),
    {
        assert(e06_decision::check_matches_spec(
            evidence_types::RuleCheck::AnySelected,
            eligibility,
            status,
        ));
    }

    proof fn verify_selected_checks_respect_eligibility_and_status(
        eligibility: evidence_types::ResourceEligibility,
        status: evidence_types::FindingStatus,
    )
        ensures
            e06_decision::check_matches_spec(
                evidence_types::RuleCheck::SelectedEligible,
                eligibility,
                status,
            ) == (eligibility == evidence_types::ResourceEligibility::Eligible
                && status == evidence_types::FindingStatus::SelectedEligible),
            e06_decision::check_matches_spec(
                evidence_types::RuleCheck::SelectedDefault,
                eligibility,
                status,
            ) == (eligibility == evidence_types::ResourceEligibility::Default
                && status == evidence_types::FindingStatus::SelectedDefault),
    {
        assert(e06_decision::check_matches_spec(
            evidence_types::RuleCheck::SelectedEligible,
            eligibility,
            status,
        ) == (eligibility == evidence_types::ResourceEligibility::Eligible
            && status == evidence_types::FindingStatus::SelectedEligible));
        assert(e06_decision::check_matches_spec(
            evidence_types::RuleCheck::SelectedDefault,
            eligibility,
            status,
        ) == (eligibility == evidence_types::ResourceEligibility::Default
            && status == evidence_types::FindingStatus::SelectedDefault));
    }

    fn main() {}
}
