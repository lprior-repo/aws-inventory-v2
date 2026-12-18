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

    pub(crate) open spec fn check_matches_spec(
        check: RuleCheck,
        eligibility: ResourceEligibility,
        status: FindingStatus,
    ) -> bool {
        selected_spec(status)
            && match (check, eligibility, status) {
                (RuleCheck::SelectedEligible, ResourceEligibility::Eligible, FindingStatus::SelectedEligible)
                | (RuleCheck::SelectedDefault, ResourceEligibility::Default, FindingStatus::SelectedDefault)
                | (RuleCheck::AnySelected, _, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault)
                | (RuleCheck::EligibilityIs(ResourceEligibility::Eligible), ResourceEligibility::Eligible, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault)
                | (RuleCheck::EligibilityIs(ResourceEligibility::Default), ResourceEligibility::Default, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault) => true,
                _ => false,
            }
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
#[cfg_attr(flux, flux::sig(fn(status: FindingStatus) -> bool[
    status == FindingStatus::SelectedEligible || status == FindingStatus::SelectedDefault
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
    result == check_matches_spec(check, eligibility, status),
))]
#[cfg_attr(flux, flux::sig(fn(check: RuleCheck, eligibility: ResourceEligibility, status: FindingStatus) -> bool[
    (status == FindingStatus::SelectedEligible || status == FindingStatus::SelectedDefault) &&
    ((check == RuleCheck::SelectedEligible && eligibility == ResourceEligibility::Eligible && status == FindingStatus::SelectedEligible) ||
     (check == RuleCheck::SelectedDefault && eligibility == ResourceEligibility::Default && status == FindingStatus::SelectedDefault) ||
     check == RuleCheck::AnySelected ||
     (check == RuleCheck::EligibilityIs(ResourceEligibility::Eligible) && eligibility == ResourceEligibility::Eligible) ||
     (check == RuleCheck::EligibilityIs(ResourceEligibility::Default) && eligibility == ResourceEligibility::Default))
]))]
pub(crate) fn check_matches(check: RuleCheck, eligibility: ResourceEligibility, status: FindingStatus) -> bool {
    let matches = selected(status)
        && matches!(
            (check, eligibility, status),
            (RuleCheck::SelectedEligible, ResourceEligibility::Eligible, FindingStatus::SelectedEligible)
                | (RuleCheck::SelectedDefault, ResourceEligibility::Default, FindingStatus::SelectedDefault)
                | (RuleCheck::AnySelected, _, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault)
                | (RuleCheck::EligibilityIs(ResourceEligibility::Eligible), ResourceEligibility::Eligible, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault)
                | (RuleCheck::EligibilityIs(ResourceEligibility::Default), ResourceEligibility::Default, FindingStatus::SelectedEligible | FindingStatus::SelectedDefault)
        );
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
