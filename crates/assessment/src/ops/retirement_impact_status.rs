#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum RetirementImpactStatus {
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[0]))]
    Impacted,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[1]))]
    NoImpactWithinVerifiedScope,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[2]))]
    Incomplete,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[3]))]
    Unresolved,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[4]))]
    Ambiguous,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[5]))]
    Unmapped,
    #[cfg_attr(flux, flux::variant(RetirementImpactStatus[6]))]
    Unverified,
}
