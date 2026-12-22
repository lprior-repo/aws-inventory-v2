#![feature(proc_macro_hygiene)]
#[cfg_attr(inventory_verus, verus_verify)]
#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod wec208_decision;

use vstd::prelude::*;
use wec208_decision::{
    CheckId, CoverageDecision, CoverageFailure, CoverageScope, NotAssessedReason, PlanKind,
};

verus! {

exec fn deployed_assess_eligibility_guard_witness() {
    reveal(wec208_decision::assessment_guard_specs::assessment_eligible_spec);
    reveal(wec208_decision::plan_kind_matches_spec);
    reveal(wec208_decision::text_matches_spec);
    reveal(wec208_decision::text_is_present_spec);
    proof {
        reveal_strlit("AWS::EC2::Instance");
        reveal_strlit("AWS::EC2::Other");
        reveal_strlit("i-0abc1234");
        reveal_strlit("i-0def4567");
        reveal_strlit("m7i.large");
        reveal_strlit("");
    }
    let instance_kind = "AWS::EC2::Instance";
    let other_kind = "AWS::EC2::Other";
    let instance_type = "m7i.large";
    let accepted = wec208_decision::assessment_eligible(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        instance_kind,
        instance_kind,
        "i-0abc1234",
        "i-0abc1234",
        instance_type,
    );
    assert(accepted);
    let wrong_kind = wec208_decision::assessment_eligible(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        other_kind,
        instance_kind,
        "i-0abc1234",
        "i-0abc1234",
        instance_type,
    );
    assert(!wrong_kind);
    let wrong_subject = wec208_decision::assessment_eligible(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        "AWS::EC2::Instance",
        "AWS::EC2::Instance",
        "i-0def4567",
        "i-0abc1234",
        "m7i.large",
    );
    assert(!wrong_subject);
    let missing_type = wec208_decision::assessment_eligible(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        instance_kind,
        instance_kind,
        "i-0abc1234",
        "i-0abc1234",
        "",
    );
    assert(!missing_type);
    let wrong_plan = wec208_decision::assessment_eligible(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Compute,
        instance_kind,
        instance_kind,
        "i-0abc1234",
        "i-0abc1234",
        instance_type,
    );
    assert(!wrong_plan);
}

exec fn deployed_unscoped_ec2_witness() {
    let unscoped = wec208_decision::is_unscoped(CoverageScope::Unscoped);
    let unknown = wec208_decision::is_unscoped(CoverageScope::Unknown);
    let subject_scoped = wec208_decision::is_unscoped(CoverageScope::SubjectScoped);
    assert(unscoped);
    assert(!unknown);
    assert(!subject_scoped);
}

exec fn plan_input(id: CheckId, plan: PlanKind) -> (result: bool)
    ensures
        result == (id == CheckId::ComputePlanUnscopedCoverage && plan == PlanKind::Compute || id
            == CheckId::Ec2InstancePlanUnscopedCoverage && plan == PlanKind::Ec2Instance),
{
    let result = wec208_decision::plan_kind_matches(id, plan);
    assert(result == (id == CheckId::ComputePlanUnscopedCoverage && plan == PlanKind::Compute || id
        == CheckId::Ec2InstancePlanUnscopedCoverage && plan == PlanKind::Ec2Instance));
    result
}

exec fn exact_threshold_and_adjacent_witness() {
    let below = wec208_decision::is_below_threshold(949i128, 950i128);
    let exact = wec208_decision::is_below_threshold(950i128, 950i128);
    let above = wec208_decision::is_below_threshold(951i128, 950i128);
    assert(below == (949 >= 0 && 949 < 950));
    assert(below);
    assert(exact == (950 >= 0 && 950 < 950));
    assert(!exact);
    assert(above == (951 >= 0 && 951 < 950));
    assert(!above);
}

exec fn production_classification_witnesses() {
    reveal(wec208_decision::plan_coverage_result_spec);
    reveal(wec208_decision::classify_coverage_spec);
    reveal(wec208_decision::plan_kind_matches_spec);
    reveal(wec208_decision::threshold_matches);
    let valid_plan = plan_input(CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Ec2Instance);
    let wrong_plan = plan_input(CheckId::Ec2InstancePlanUnscopedCoverage, PlanKind::Compute);
    assert(valid_plan);
    assert(!wrong_plan);
    let flagged = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(900),
        Some(720),
        720,
        950,
    );
    let unknown = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unknown,
        Some(900),
        Some(720),
        720,
        950,
    );
    let scoped = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::SubjectScoped,
        Some(900),
        Some(720),
        720,
        950,
    );
    let missing_coverage = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        None,
        Some(720),
        720,
        950,
    );
    let missing_interval = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(900),
        None,
        720,
        950,
    );
    let short_interval = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(900),
        Some(719),
        720,
        950,
    );
    let invalid_coverage = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(1001),
        Some(720),
        720,
        950,
    );
    let exact_threshold = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(950),
        Some(720),
        720,
        950,
    );
    let below_threshold = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(949),
        Some(720),
        720,
        950,
    );
    let above_threshold = wec208_decision::classify_plan_coverage(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(951),
        Some(720),
        720,
        950,
    );
    assert(flagged == wec208_decision::plan_coverage_result_spec(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unscoped,
        Some(900),
        Some(720),
        720,
        950,
    ));
    assert(unknown == wec208_decision::plan_coverage_result_spec(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        PlanKind::Ec2Instance,
        CoverageScope::Unknown,
        Some(900),
        Some(720),
        720,
        950,
    ));
    assert(flagged == CoverageDecision::Flagged);
    assert(unknown == CoverageDecision::NotAssessed(CoverageFailure::MissingCoverageObservation));
    assert(scoped == CoverageDecision::NotEligible);
    assert(missing_coverage == CoverageDecision::NotAssessed(
        CoverageFailure::MissingCoverageObservation,
    ));
    assert(missing_interval == CoverageDecision::NotAssessed(CoverageFailure::MissingLookback));
    assert(short_interval == CoverageDecision::NotAssessed(CoverageFailure::IncompleteLookback));
    assert(invalid_coverage == CoverageDecision::NotAssessed(CoverageFailure::InvalidQuantity));
    assert(exact_threshold == CoverageDecision::BelowThreshold);
    assert(below_threshold == CoverageDecision::Flagged);
    assert(above_threshold == CoverageDecision::BelowThreshold);
}

exec fn deployed_billing_dependency_witnesses() {
    let valid = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202612),
        Some(7_200_000_000_000),
        true,
        720,
    );
    let no_coverage_period = wec208_decision::validated_billed_hours(
        None,
        Some(202612),
        Some(7_200_000_000_000),
        true,
        720,
    );
    let period_mismatch = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202611),
        Some(7_200_000_000_000),
        true,
        720,
    );
    let no_usage = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202612),
        None,
        true,
        720,
    );
    let usage_period_missing = wec208_decision::validated_billed_hours(
        Some(202611),
        Some(202612),
        Some(7_200_000_000_000),
        true,
        720,
    );
    let invalid_unit = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202612),
        Some(7_200_000_000_000),
        false,
        720,
    );
    let negative_usage = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202612),
        Some(-1),
        true,
        720,
    );
    let overflow = wec208_decision::validated_billed_hours(
        Some(202612),
        Some(202612),
        Some(0),
        true,
        i128::MAX,
    );
    let matching_publication = wec208_decision::publication_period_matches(Some(202612), 202612);
    let mismatching_publication = wec208_decision::publication_period_matches(Some(202612), 202611);
    let unspecified_publication = wec208_decision::publication_period_matches(None, 202611);
    assert(valid == Ok(7_200_000_000_000i128));
    assert(no_coverage_period == Err(NotAssessedReason::MissingPeriodBinding));
    assert(period_mismatch == Err(NotAssessedReason::MissingPeriodBinding));
    assert(no_usage == Err(NotAssessedReason::MissingBilledUsage));
    assert(usage_period_missing == Err(NotAssessedReason::MissingPeriodBinding));
    assert(invalid_unit == Err(NotAssessedReason::InvalidQuantity));
    assert(negative_usage == Err(NotAssessedReason::InvalidQuantity));
    assert(overflow == Err(NotAssessedReason::ArithmeticOverflow));
    assert(matching_publication);
    assert(!mismatching_publication);
    assert(unspecified_publication);
}

} // verus!
