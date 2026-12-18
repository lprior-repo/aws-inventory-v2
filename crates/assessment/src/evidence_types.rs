#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceEligibility {
    #[cfg_attr(flux, flux::variant(ResourceEligibility[0]))]
    Eligible,
    #[cfg_attr(flux, flux::variant(ResourceEligibility[1]))]
    Default,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingStatus {
    #[cfg_attr(flux, flux::variant(FindingStatus[0]))]
    SelectedEligible,
    #[cfg_attr(flux, flux::variant(FindingStatus[1]))]
    SelectedDefault,
    #[cfg_attr(flux, flux::variant(FindingStatus[2]))]
    Held,
    #[cfg_attr(flux, flux::variant(FindingStatus[3]))]
    Suppressed,
    #[cfg_attr(flux, flux::variant(FindingStatus[4]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, expected_eligibility: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleCheck {
    #[cfg_attr(flux, flux::variant(RuleCheck[0, 0]))]
    SelectedEligible,
    #[cfg_attr(flux, flux::variant(RuleCheck[1, 0]))]
    SelectedDefault,
    #[cfg_attr(flux, flux::variant(RuleCheck[2, 0]))]
    AnySelected,
    #[cfg_attr(flux, flux::variant((ResourceEligibility[@eligibility]) -> RuleCheck[3, eligibility]))]
    EligibilityIs(ResourceEligibility),
}
