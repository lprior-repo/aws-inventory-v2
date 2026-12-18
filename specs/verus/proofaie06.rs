#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/evidence_types.rs"]
mod evidence_types;
#[path = "../../crates/assessment/src/evidence/e06/decision.rs"]
mod e06_decision;

#[cfg(inventory_verus)]
verus! {
    fn verify_production_classifier_any_selected(
        fact: &u8,
        eligibility: evidence_types::ResourceEligibility,
        status: evidence_types::FindingStatus,
    ) -> (result: e06_decision::ClassifiedFact<'_, u8, u8>)
        requires
            status == evidence_types::FindingStatus::SelectedEligible
                || status == evidence_types::FindingStatus::SelectedDefault,
        ensures
            result.fact == fact,
            e06_decision::disposition_class(result.disposition) == e06_decision::FactClass::Finding,
    {
        e06_decision::classify_fact(
            fact,
            e06_decision::CheckInput {
                check: evidence_types::RuleCheck::AnySelected,
                eligibility,
                status,
            },
            e06_decision::SkipReasons {
                held: 1u8,
                suppressed: 2u8,
                unknown: 3u8,
            },
        )
    }

    fn verify_production_classifier_unknown_skip(
        fact: &u8,
        check: evidence_types::RuleCheck,
        eligibility: evidence_types::ResourceEligibility,
    ) -> (result: e06_decision::ClassifiedFact<'_, u8, u8>)
        ensures
            result.fact == fact,
            e06_decision::disposition_class(result.disposition) == e06_decision::FactClass::UnknownSkip,
    {
        e06_decision::classify_fact(
            fact,
            e06_decision::CheckInput {
                check,
                eligibility,
                status: evidence_types::FindingStatus::Unknown,
            },
            e06_decision::SkipReasons {
                held: 1u8,
                suppressed: 2u8,
                unknown: 3u8,
            },
        )
    }

    fn main() {
        let fact = 7u8;
        let eligible = verify_production_classifier_any_selected(
            &fact,
            evidence_types::ResourceEligibility::Eligible,
            evidence_types::FindingStatus::SelectedEligible,
        );
        assert(eligible.fact == &fact);
        let default = verify_production_classifier_any_selected(
            &fact,
            evidence_types::ResourceEligibility::Default,
            evidence_types::FindingStatus::SelectedDefault,
        );
        assert(default.fact == &fact);
        let unknown = verify_production_classifier_unknown_skip(
            &fact,
            evidence_types::RuleCheck::AnySelected,
            evidence_types::ResourceEligibility::Eligible,
        );
        assert(unknown.fact == &fact);
    }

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
}
