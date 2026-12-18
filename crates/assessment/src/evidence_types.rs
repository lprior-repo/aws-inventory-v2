#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceEligibility {
    Eligible,
    Default,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingStatus {
    SelectedEligible,
    SelectedDefault,
    Held,
    Suppressed,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleCheck {
    SelectedEligible,
    SelectedDefault,
    AnySelected,
    EligibilityIs(ResourceEligibility),
}
