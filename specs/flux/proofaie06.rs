#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/evidence_types.rs"]
mod evidence_types;
#[path = "../../crates/assessment/src/evidence/e06/decision.rs"]
mod e06_decision;

#[flux::sig(fn() -> bool[true])]
pub fn accepts_selected_eligible() -> bool {
    e06_decision::check_matches(
        evidence_types::RuleCheck::SelectedEligible,
        evidence_types::ResourceEligibility::Eligible,
        evidence_types::FindingStatus::SelectedEligible,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_unknown_status() -> bool {
    e06_decision::check_matches(
        evidence_types::RuleCheck::AnySelected,
        evidence_types::ResourceEligibility::Eligible,
        evidence_types::FindingStatus::Unknown,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn accepts_default_eligibility() -> bool {
    e06_decision::check_matches(
        evidence_types::RuleCheck::EligibilityIs(evidence_types::ResourceEligibility::Default),
        evidence_types::ResourceEligibility::Default,
        evidence_types::FindingStatus::SelectedDefault,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn rejects_selected_default_for_eligible() -> bool {
    e06_decision::check_matches(
        evidence_types::RuleCheck::SelectedDefault,
        evidence_types::ResourceEligibility::Eligible,
        evidence_types::FindingStatus::SelectedDefault,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn selected_status_is_selected() -> bool {
    e06_decision::selected(evidence_types::FindingStatus::SelectedEligible)
}

#[flux::sig(fn() -> bool[false])]
pub fn unknown_status_is_not_selected() -> bool {
    e06_decision::selected(evidence_types::FindingStatus::Unknown)
}
