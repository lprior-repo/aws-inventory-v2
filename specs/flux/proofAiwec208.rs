#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod decision;

#[path = "../../crates/assessment/src/waste/wec208.rs"]
mod production;

#[flux::sig(fn(scope: decision::CoverageScope[@scope]) -> bool{v: v == (scope == 0)}))]
pub fn production_unscoped_classifier(scope: decision::CoverageScope) -> bool {
    decision::is_unscoped(scope)
}

#[flux::sig(fn(coverage: i128) -> bool{v: v == (0 <= coverage && coverage <= 1000)}))]
pub fn production_coverage_range(coverage: i128) -> bool {
    decision::coverage_is_admissible(coverage)
}

#[flux::sig(fn(coverage: i128, threshold: i128) -> bool{v: v == (0 <= coverage && coverage < threshold)}))]
pub fn production_threshold_comparison(coverage: i128, threshold: i128) -> bool {
    decision::is_below_threshold(coverage, threshold)
}

#[flux::sig(fn(id: decision::CheckId[@check], plan: decision::PlanKind[@plan]) -> bool{v: v == ((check == 0 && plan == 0) || (check == 1 && plan == 1))}))]
pub fn production_check_plan_binding(
    id: decision::CheckId,
    plan: decision::PlanKind,
) -> bool {
    decision::plan_kind_matches(id, plan)
}

#[flux::sig(fn() -> bool[true])]
pub fn ec2_instance_check_accepts_only_instance_plan() -> bool {
    production_check_plan_binding(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn ec2_instance_check_rejects_compute_plan() -> bool {
    production_check_plan_binding(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Compute,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn compute_check_accepts_compute_plan() -> bool {
    production_check_plan_binding(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn compute_check_rejects_instance_plan() -> bool {
    production_check_plan_binding(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_classifier_accepts_coverage() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_exact_threshold_is_not_flagged() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(950),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::BelowThreshold
}

#[flux::sig(fn() -> bool[false])]
pub fn production_compute_adjacent_short_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(719),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_compute_out_of_range_coverage_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(1001),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_compute_missing_coverage_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        None,
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_compute_missing_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(949),
        None,
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_compute_negative_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(-1),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[true])]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn production_ec2_instance_classifier_accepts_coverage() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn production_ec2_instance_classifier_rejects_compute_plan() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_ec2_instance_classifier_rejects_missing_coverage() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        None,
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_ec2_instance_classifier_rejects_missing_lookback() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        None,
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_720_hour_lookback_is_accepted() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn adjacent_719_hour_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(719),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_ec2_instance_adjacent_short_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(719),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn production_ec2_instance_out_of_range_coverage_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(1001),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_lookback_is_rejected() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(-1),
        720,
        950,
    ) == decision::CoverageDecision::NotAssessed(decision::CoverageFailure::InvalidQuantity)
}


#[flux::sig(fn() -> bool[true])]
pub fn exact_950_permille_threshold_is_not_flagged() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(950),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::BelowThreshold
}

#[flux::sig(fn() -> bool[false])]
pub fn adjacent_949_permille_threshold_is_not_below() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::BelowThreshold
}

#[flux::sig(fn() -> bool[false])]
pub fn missing_lookback_cannot_flag() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        Some(949),
        None,
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn subject_scoped_coverage_cannot_flag() -> bool {
    decision::classify_plan_coverage(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::SubjectScoped,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[false])]
pub fn unknown_coverage_scope_cannot_flag() -> bool {
    decision::classify_coverage(
        decision::CoverageScope::Unknown,
        Some(949),
        Some(720),
        720,
        950,
    ) == decision::CoverageDecision::Flagged
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_coverage_bounds_admitted() -> bool {
    decision::coverage_is_admissible(0) && decision::coverage_is_admissible(1000)
}

#[flux::sig(fn() -> bool[false])]
pub fn adjacent_out_of_range_coverage_rejected() -> bool {
    decision::coverage_is_admissible(-1) || decision::coverage_is_admissible(1001)
}
