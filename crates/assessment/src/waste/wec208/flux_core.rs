#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ComputePlanUnscopedCoverage,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    Ec2InstancePlanUnscopedCoverage,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanKind {
    #[cfg_attr(flux, flux::variant(PlanKind[0]))]
    Compute,
    #[cfg_attr(flux, flux::variant(PlanKind[1]))]
    Ec2Instance,
}

#[cfg_attr(flux, flux::sig(fn(id: CheckId[@check], plan: PlanKind[@plan_kind]) -> bool[(check == 0 && plan_kind == 0) || (check == 1 && plan_kind == 1)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::verus_specs::plan_kind_matches_spec(id, plan),
))]
pub fn plan_kind_matches(id: CheckId, plan: PlanKind) -> bool {
    match (id, plan) {
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute)
        | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance) => true,
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Ec2Instance)
        | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Compute) => false,
    }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageFailure {
    #[cfg_attr(flux, flux::variant(CoverageFailure[0]))]
    MissingCoverageObservation,
    #[cfg_attr(flux, flux::variant(CoverageFailure[1]))]
    MissingLookback,
    #[cfg_attr(flux, flux::variant(CoverageFailure[2]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(CoverageFailure[3]))]
    IncompleteLookback,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, failure: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageDecision {
    #[cfg_attr(flux, flux::variant(CoverageDecision[0, 0]))]
    Flagged,
    #[cfg_attr(flux, flux::variant(CoverageDecision[1, 0]))]
    BelowThreshold,
    #[cfg_attr(flux, flux::variant((CoverageFailure[@failure]) -> CoverageDecision[2, failure]))]
    NotAssessed(CoverageFailure),
    #[cfg_attr(flux, flux::variant(CoverageDecision[3, 0]))]
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (0 <= coverage && coverage <= 1000),))]
#[cfg_attr(flux, flux::sig(fn(coverage: i128) -> bool{v: v == (0 <= coverage && coverage <= 1000)}))]
pub fn coverage_is_admissible(coverage: i128) -> bool {
    0 <= coverage && coverage <= 1000
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (coverage >= 0 && coverage < threshold),))]
#[cfg_attr(flux, flux::sig(fn(coverage: i128, threshold: i128) -> bool{v: v == (0 <= coverage && coverage < threshold)}))]
pub fn is_below_threshold(coverage: i128, threshold: i128) -> bool {
    coverage >= 0 && coverage < threshold
}
