#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ComputePlanUnscopedCoverage,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    Ec2InstancePlanUnscopedCoverage,
}

#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanKind {
    #[cfg_attr(flux, flux::variant(PlanKind[0]))]
    Compute,
    #[cfg_attr(flux, flux::variant(PlanKind[1]))]
    Ec2Instance,
}

#[cfg_attr(flux, flux::sig(fn(id: CheckId[@check], plan: PlanKind[@plan]) -> bool{v: v == ((check == 0 && plan == 0) || (check == 1 && plan == 1))}))]
pub fn plan_kind_matches(id: CheckId, plan: PlanKind) -> bool {
    matches!((id, plan),
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute)
            | (CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance))
}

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

#[cfg_attr(flux, flux::sig(fn(coverage: i128) -> bool{v: v == (0 <= coverage && coverage <= 1000)}))]
pub fn coverage_is_admissible(coverage: i128) -> bool { (0..=1000).contains(&coverage) }

#[cfg_attr(flux, flux::sig(fn(coverage: i128, threshold: i128) -> bool{v: v == (0 <= coverage && coverage < threshold)}))]
pub fn is_below_threshold(coverage: i128, threshold: i128) -> bool { coverage >= 0 && coverage < threshold }

#[cfg_attr(flux, flux::sig(fn(id: CheckId[@check], plan: PlanKind[@plan], scope: CoverageScope[@scope], coverage: Option<i128>, lookback: Option<i128>, required_lookback: i128, threshold: i128) -> CoverageDecision[if check != plan || scope != 0 || coverage is None || lookback is None || coverage->Some_0 < 0 || coverage->Some_0 > 1000 || lookback->Some_0 < required_lookback { 3 } else if coverage->Some_0 < threshold { 0 } else { 1 }]))]
pub fn classify_plan_coverage(id: CheckId, plan: PlanKind, scope: CoverageScope, coverage: Option<i128>, lookback: Option<i128>, required_lookback: i128, threshold: i128) -> CoverageDecision {
    if !plan_kind_matches(id, plan) { return CoverageDecision::NotEligible; }
    if matches!(scope, CoverageScope::SubjectScoped) { return CoverageDecision::NotEligible; }
    if matches!(scope, CoverageScope::Unknown) { return CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation); }
    let Some(observed) = coverage else { return CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation); };
    let Some(interval) = lookback else { return CoverageDecision::NotAssessed(CoverageFailure::MissingLookback); };
    if !coverage_is_admissible(observed) || interval < 0 { return CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity); }
    if interval < required_lookback { return CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback); }
    if is_below_threshold(observed, threshold) { CoverageDecision::Flagged } else { CoverageDecision::BelowThreshold }
}
