#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/ops/eks_extended_cost/decision.rs"]
mod production;

#[cfg(inventory_verus)]
verus! {
    proof fn production_intersection_obeys_half_open_boundary() {
        production::intersection_is_exact_half_open(0, 172_800_000, 86_400_000, 259_200_000);
        production::intersection_is_exact_half_open(0, 86_400_000, 86_400_000, 172_800_000);
        production::intersection_is_exact_half_open(0, 172_800_000, 0, 86_400_000);
    }

    proof fn production_requires_verified_scope_and_local_rate_inputs() {
        production::admitted_scope_requirements_are_conjunctive();
    }

    proof fn production_assessment_maps_real_gate_outcomes() {
        production::production_outcome_requires_admission_overlap_and_rate();
        let matched_regional_rate = production::assessment_decision_spec(true, true, true);
        let missing_regional_rate = production::assessment_decision_spec(true, true, false);
        assert(matched_regional_rate == production::CostConclusion::Estimated);
        assert(missing_regional_rate == production::CostConclusion::Unknown);
        assert(missing_regional_rate != production::CostConclusion::NoCharge);
        let rejected_evidence = production::assessment_decision_spec(false, true, true);
        assert(rejected_evidence == production::CostConclusion::Unknown);
    }

    proof fn production_hours_preserve_exact_decimal_duration() {
        production::scaled_hours_result_is_exact(86_400_000);
        production::scaled_hours_result_is_exact(3_600_000);
        production::scaled_hours_result_is_exact(5_400_000);
        production::scaled_hours_result_is_exact(1);
        production::scaled_hours_result_is_exact(i64::MAX);
    }
}

#[cfg(flux)]
fn production_contracts_are_consumed() {
    let interval = production::intersect(0, 172_800_000, 86_400_000, 259_200_000);
    let hours = production::scaled_hours(5_400_000);
    let _ = (interval, hours);
}
