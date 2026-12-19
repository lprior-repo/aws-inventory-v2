#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/evidence/e06/decision.rs"]
mod e06_decision;
#[cfg(inventory_verus)]
#[path = "crates/assessment/src/evidence_types.rs"]
mod evidence_types;

#[cfg(inventory_verus)]
verus! {
    fn exercise_unknown_check<'a>(
        fact: &'a u8,
        check: evidence_types::RuleCheck,
        eligibility: evidence_types::ResourceEligibility,
    ) -> (result: e06_decision::ClassifiedFact<'a, u8, u8>)
        ensures
            result.fact == fact,
            e06_decision::disposition_class(result.disposition)
                == e06_decision::FactClass::UnknownSkip,
    {
        let result = e06_decision::classify_fact(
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
        );
        proof {
            verify_unknown_spec_classifies_as_typed_skip(check, eligibility);
            assert(e06_decision::disposition_class(result.disposition)
                == e06_decision::FactClass::UnknownSkip);
        }
        result
    }

    struct SharedFactChecks<'a> {
        any_selected: e06_decision::ClassifiedFact<'a, u8, u8>,
        selected_eligible: e06_decision::ClassifiedFact<'a, u8, u8>,
    }

    fn exercise_production_shared_fact<'a>(
        fact: &'a u8,
    ) -> (result: SharedFactChecks<'a>)
        ensures
            result.any_selected.fact == fact,
            result.selected_eligible.fact == fact,
            e06_decision::disposition_class(result.any_selected.disposition)
                == e06_decision::FactClass::Finding,
            e06_decision::disposition_class(result.selected_eligible.disposition)
                == e06_decision::FactClass::Finding,
    {
        let any_selected = e06_decision::classify_fact(
            fact,
            e06_decision::CheckInput {
                check: evidence_types::RuleCheck::AnySelected,
                eligibility: evidence_types::ResourceEligibility::Eligible,
                status: evidence_types::FindingStatus::SelectedEligible,
            },
            e06_decision::SkipReasons {
                held: 1u8,
                suppressed: 2u8,
                unknown: 3u8,
            },
        );
        let selected_eligible = e06_decision::classify_fact(
            fact,
            e06_decision::CheckInput {
                check: evidence_types::RuleCheck::SelectedEligible,
                eligibility: evidence_types::ResourceEligibility::Eligible,
                status: evidence_types::FindingStatus::SelectedEligible,
            },
            e06_decision::SkipReasons {
                held: 1u8,
                suppressed: 2u8,
                unknown: 3u8,
            },
        );
        SharedFactChecks {
            any_selected,
            selected_eligible,
        }
    }

    proof fn verify_unknown_spec_classifies_as_typed_skip(
        check: evidence_types::RuleCheck,
        eligibility: evidence_types::ResourceEligibility,
    )
        ensures
            e06_decision::classify_spec(check, eligibility, evidence_types::FindingStatus::Unknown)
                == e06_decision::FactClass::UnknownSkip,
    {
        assert(!e06_decision::check_matches_spec(
            check,
            eligibility,
            evidence_types::FindingStatus::Unknown,
        ));
        assert(e06_decision::classify_spec(
            check,
            eligibility,
            evidence_types::FindingStatus::Unknown,
        ) == e06_decision::FactClass::UnknownSkip);
    }

    fn main() {
        let fact = 7u8;
        let shared = exercise_production_shared_fact(&fact);
        assert(shared.any_selected.fact == &fact);
        assert(shared.selected_eligible.fact == &fact);
        let unknown = exercise_unknown_check(
            &fact,
            evidence_types::RuleCheck::AnySelected,
            evidence_types::ResourceEligibility::Eligible,
        );
        assert(unknown.fact == &fact);
    }
}
