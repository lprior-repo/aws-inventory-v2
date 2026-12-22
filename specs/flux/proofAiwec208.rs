#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod decision;
#[flux::sig(fn() -> bool[true])]
pub fn production_assess_accepts_complete_ec2_instance() -> bool {
    decision::assessment_eligible_facts(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        true,
        true,
        true,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn compute_assess_rejects_instance_plan() -> bool {
    !decision::assessment_eligible_facts(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        true,
        true,
        true,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn production_assess_rejects_missing_instance_type() -> bool {
    !decision::assessment_eligible_facts(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        true,
        true,
        false,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn production_assess_rejects_mismatched_subject() -> bool {
    !decision::assessment_eligible_facts(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        true,
        false,
        true,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn production_assess_rejects_wrong_resource_kind() -> bool {
    !decision::assessment_eligible_facts(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        false,
        true,
        true,
    )
}

#[flux::sig(fn(scope: decision::CoverageScope[@scope_index]) -> bool{v: v == (scope_index == 0)})]
pub fn production_unscoped_classifier(scope: decision::CoverageScope) -> bool {
    decision::is_unscoped(scope)
}

#[flux::sig(fn(coverage: i128) -> bool{v: v == (0 <= coverage && coverage <= 1000)})]
pub fn production_coverage_range(coverage: i128) -> bool {
    decision::coverage_is_admissible(coverage)
}

#[flux::sig(fn(coverage: i128, threshold: i128) -> bool{v: v == (0 <= coverage && coverage < threshold)})]
pub fn production_threshold_comparison(coverage: i128, threshold: i128) -> bool {
    decision::is_below_threshold(coverage, threshold)
}

#[flux::sig(fn(id: decision::CheckId[@check], plan: decision::PlanKind[@plan_kind]) -> bool{result: result == ((check == 0 && plan_kind == 0) || (check == 1 && plan_kind == 1))})]
pub fn production_check_plan_binding(id: decision::CheckId, plan: decision::PlanKind) -> bool {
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
    decision::is_flagged(decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        720,
        720,
        950,
    ))
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_exact_threshold_is_not_flagged() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        950,
        true,
        720,
        720,
        950,
    )) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_adjacent_short_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        719,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 3
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_out_of_range_coverage_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        1001,
        true,
        720,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 2
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_missing_coverage_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        false,
        0,
        true,
        720,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_missing_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        949,
        false,
        0,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn production_compute_negative_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::ComputePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        -1,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 2
}

#[cfg_attr(inventory_verus, verus_verify)]
#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_classifier_accepts_coverage() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        720,
        720,
        950,
    )) == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_classifier_rejects_compute_plan() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Compute,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        720,
        720,
        950,
    )) == 3
}

#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_classifier_rejects_missing_coverage() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        false,
        0,
        true,
        720,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_classifier_rejects_missing_lookback() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        false,
        0,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_720_hour_lookback_is_accepted() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        720,
        720,
        950,
    )) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn adjacent_719_hour_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        719,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 3
}

#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_adjacent_short_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        719,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 3
}

#[flux::sig(fn() -> bool[true])]
pub fn production_ec2_instance_out_of_range_coverage_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        1001,
        true,
        720,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 2
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_lookback_is_rejected() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        -1,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 2
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_950_permille_threshold_is_not_flagged() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        950,
        true,
        720,
        720,
        950,
    )) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn adjacent_949_permille_threshold_is_not_below() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        true,
        720,
        720,
        950,
    )) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn missing_lookback_cannot_flag() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unscoped,
        true,
        949,
        false,
        0,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn subject_scoped_coverage_cannot_flag() -> bool {
    decision::coverage_decision_kind(decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::SubjectScoped,
        true,
        949,
        true,
        720,
        720,
        950,
    )) == 3
}

#[flux::sig(fn() -> bool[true])]
pub fn unknown_coverage_scope_cannot_flag() -> bool {
    let result = decision::classify_coverage_values(
        decision::CheckId::Ec2InstancePlanUnscopedCoverage,
        decision::PlanKind::Ec2Instance,
        decision::CoverageScope::Unknown,
        true,
        949,
        true,
        720,
        720,
        950,
    );
    decision::coverage_decision_kind(result) == 2 && decision::coverage_failure_code(result) == 0
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_coverage_bounds_admitted() -> bool {
    decision::coverage_is_admissible(0) && decision::coverage_is_admissible(1000)
}

#[flux::sig(fn() -> bool[false])]
pub fn adjacent_out_of_range_coverage_rejected() -> bool {
    decision::coverage_is_admissible(-1) || decision::coverage_is_admissible(1001)
}
