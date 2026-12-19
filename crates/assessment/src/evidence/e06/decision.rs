use crate::evidence_types::{FindingStatus, ResourceEligibility, RuleCheck};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FactDisposition<R> {
    Finding,
    HeldSkip(R),
    SuppressedSkip(R),
    UnknownSkip(R),
    NotMatched,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ClassifiedFact<'a, T, R> {
    pub(crate) fact: &'a T,
    pub(crate) disposition: FactDisposition<R>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CheckInput {
    pub(crate) check: RuleCheck,
    pub(crate) eligibility: ResourceEligibility,
    pub(crate) status: FindingStatus,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SkipReasons<R> {
    pub(crate) held: R,
    pub(crate) suppressed: R,
    pub(crate) unknown: R,
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum FactClass {
        Finding,
        HeldSkip,
        SuppressedSkip,
        UnknownSkip,
        NotMatched,
    }

    pub(crate) open spec fn selected_spec(status: FindingStatus) -> bool {
        match status {
            FindingStatus::SelectedEligible | FindingStatus::SelectedDefault => true,
            FindingStatus::Held | FindingStatus::Suppressed | FindingStatus::Unknown => false,
        }
    }

    pub(crate) open spec fn eligibility_code_spec(eligibility: ResourceEligibility) -> int {
        match eligibility {
            ResourceEligibility::Eligible => 0,
            ResourceEligibility::Default => 1,
        }
    }

    pub(crate) open spec fn status_code_spec(status: FindingStatus) -> int {
        match status {
            FindingStatus::SelectedEligible => 0,
            FindingStatus::SelectedDefault => 1,
            FindingStatus::Held => 2,
            FindingStatus::Suppressed => 3,
            FindingStatus::Unknown => 4,
        }
    }

    pub(crate) open spec fn check_kind_spec(check: RuleCheck) -> int {
        match check {
            RuleCheck::SelectedEligible => 0,
            RuleCheck::SelectedDefault => 1,
            RuleCheck::AnySelected => 2,
            RuleCheck::EligibilityIs(_) => 3,
        }
    }

    pub(crate) open spec fn expected_eligibility_code_spec(check: RuleCheck) -> int {
        match check {
            RuleCheck::EligibilityIs(ResourceEligibility::Eligible) => 0,
            RuleCheck::EligibilityIs(ResourceEligibility::Default) => 1,
            RuleCheck::SelectedEligible | RuleCheck::SelectedDefault | RuleCheck::AnySelected => 0,
        }
    }

    pub(crate) open spec fn check_matches_spec(
        check: RuleCheck,
        eligibility: ResourceEligibility,
        status: FindingStatus,
    ) -> bool {
        let kind = check_kind_spec(check);
        let expected_eligibility = expected_eligibility_code_spec(check);
        let eligibility_code = eligibility_code_spec(eligibility);
        let status_code = status_code_spec(status);
        selected_spec(status) &&
            ((kind == 0 && eligibility_code == 0 && status_code == 0) ||
             (kind == 1 && eligibility_code == 1 && status_code == 1) ||
             kind == 2 ||
             (kind == 3 && expected_eligibility == eligibility_code))
    }

    pub(crate) open spec fn classify_spec(
        check: RuleCheck,
        eligibility: ResourceEligibility,
        status: FindingStatus,
    ) -> FactClass {
        if check_matches_spec(check, eligibility, status) {
            FactClass::Finding
        } else {
            match status {
                FindingStatus::Held => FactClass::HeldSkip,
                FindingStatus::Suppressed => FactClass::SuppressedSkip,
                FindingStatus::Unknown => FactClass::UnknownSkip,
                _ => FactClass::NotMatched,
            }
        }
    }

    pub(crate) open spec fn disposition_class<R>(disposition: FactDisposition<R>) -> FactClass {
        match disposition {
            FactDisposition::Finding => FactClass::Finding,
            FactDisposition::HeldSkip(_) => FactClass::HeldSkip,
            FactDisposition::SuppressedSkip(_) => FactClass::SuppressedSkip,
            FactDisposition::UnknownSkip(_) => FactClass::UnknownSkip,
            FactDisposition::NotMatched => FactClass::NotMatched,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == selected_spec(status),
))]
#[cfg_attr(flux, flux::sig(fn(actual_status: FindingStatus[@status]) -> bool[
    status == 0 || status == 1
]))]
pub(crate) fn selected(status: FindingStatus) -> bool {
    let selected = match status {
        FindingStatus::SelectedEligible | FindingStatus::SelectedDefault => true,
        FindingStatus::Held | FindingStatus::Suppressed | FindingStatus::Unknown => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(selected_spec);
        assert(selected == selected_spec(status));
    }
    selected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == eligibility_code_spec(eligibility),
))]
#[cfg_attr(flux, flux::sig(fn(actual_eligibility: ResourceEligibility[@code]) -> u8[code]))]
fn eligibility_code(eligibility: ResourceEligibility) -> u8 {
    match eligibility {
        ResourceEligibility::Eligible => 0,
        ResourceEligibility::Default => 1,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == status_code_spec(status),
))]
#[cfg_attr(flux, flux::sig(fn(actual_status: FindingStatus[@code]) -> u8[code]))]
fn status_code(status: FindingStatus) -> u8 {
    match status {
        FindingStatus::SelectedEligible => 0,
        FindingStatus::SelectedDefault => 1,
        FindingStatus::Held => 2,
        FindingStatus::Suppressed => 3,
        FindingStatus::Unknown => 4,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == check_kind_spec(check),
))]
#[cfg_attr(flux, flux::sig(fn(actual_check: RuleCheck[@kind, @expected_eligibility]) -> u8[kind]))]
fn check_kind(check: RuleCheck) -> u8 {
    match check {
        RuleCheck::SelectedEligible => 0,
        RuleCheck::SelectedDefault => 1,
        RuleCheck::AnySelected => 2,
        RuleCheck::EligibilityIs(_) => 3,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == expected_eligibility_code_spec(check),
))]
#[cfg_attr(flux, flux::sig(fn(actual_check: RuleCheck[@kind, @expected_eligibility]) -> u8[expected_eligibility]))]
fn expected_eligibility_code(check: RuleCheck) -> u8 {
    match check {
        RuleCheck::SelectedEligible | RuleCheck::SelectedDefault | RuleCheck::AnySelected => 0,
        RuleCheck::EligibilityIs(ResourceEligibility::Eligible) => 0,
        RuleCheck::EligibilityIs(ResourceEligibility::Default) => 1,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == check_matches_spec(check, eligibility, status),
))]
#[cfg_attr(flux, flux::sig(fn(actual_check: RuleCheck[@kind, @expected_eligibility], actual_eligibility: ResourceEligibility[@eligibility], actual_status: FindingStatus[@status]) -> bool[
    status < 2 &&
    ((kind == 0 && eligibility == 0 && status == 0) ||
     (kind == 1 && eligibility == 1 && status == 1) ||
     kind == 2 ||
     (kind == 3 && expected_eligibility == eligibility))
]))]
pub(crate) fn check_matches(
    check: RuleCheck,
    eligibility: ResourceEligibility,
    status: FindingStatus,
) -> bool {
    let rule_kind_code = check_kind(check);
    let expected_eligibility_code = expected_eligibility_code(check);
    let eligibility_code = eligibility_code(eligibility);
    let status_code = status_code(status);
    let matches = selected(status)
        && ((rule_kind_code == 0 && eligibility_code == 0 && status_code == 0)
            || (rule_kind_code == 1 && eligibility_code == 1 && status_code == 1)
            || rule_kind_code == 2
            || (rule_kind_code == 3 && expected_eligibility_code == eligibility_code));
    #[cfg(inventory_verus)]
    proof! {
        reveal(check_matches_spec);
        assert(matches == check_matches_spec(check, eligibility, status));
    }
    matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.fact == fact,
        result.disposition == if check_matches_spec(input.check, input.eligibility, input.status) {
            FactDisposition::Finding
        } else {
            match input.status {
                FindingStatus::Held => FactDisposition::HeldSkip(reasons.held),
                FindingStatus::Suppressed => FactDisposition::SuppressedSkip(reasons.suppressed),
                FindingStatus::Unknown => FactDisposition::UnknownSkip(reasons.unknown),
                FindingStatus::SelectedEligible | FindingStatus::SelectedDefault => FactDisposition::NotMatched,
            }
        },
))]
pub(crate) fn classify_fact<'a, T, R>(
    fact: &'a T,
    input: CheckInput,
    reasons: SkipReasons<R>,
) -> ClassifiedFact<'a, T, R>
where
    R: Copy + PartialEq,
{
    let matches = check_matches(input.check, input.eligibility, input.status);
    let disposition = if matches {
        FactDisposition::Finding
    } else {
        match input.status {
            FindingStatus::Held => FactDisposition::HeldSkip(reasons.held),
            FindingStatus::Suppressed => FactDisposition::SuppressedSkip(reasons.suppressed),
            FindingStatus::Unknown => FactDisposition::UnknownSkip(reasons.unknown),
            FindingStatus::SelectedEligible | FindingStatus::SelectedDefault => {
                FactDisposition::NotMatched
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(disposition == if check_matches_spec(input.check, input.eligibility, input.status) {
            FactDisposition::Finding
        } else {
            match input.status {
                FindingStatus::Held => FactDisposition::HeldSkip(reasons.held),
                FindingStatus::Suppressed => FactDisposition::SuppressedSkip(reasons.suppressed),
                FindingStatus::Unknown => FactDisposition::UnknownSkip(reasons.unknown),
                FindingStatus::SelectedEligible | FindingStatus::SelectedDefault => FactDisposition::NotMatched,
            }
        });
    }
    ClassifiedFact { fact, disposition }
}
