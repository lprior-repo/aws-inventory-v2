#[cfg(inventory_verus)]
use vstd::prelude::verus_verify;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    UnscopedSavingsPlanCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageScope {
    #[cfg_attr(flux, flux::variant(CoverageScope[0]))]
    Unscoped,
    #[cfg_attr(flux, flux::variant(CoverageScope[1]))]
    SubjectScoped,
    #[cfg_attr(flux, flux::variant(CoverageScope[2]))]
    Unknown,
}
