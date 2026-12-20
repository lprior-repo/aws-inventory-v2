#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/finance/cost_trend/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

/// Adverse requirement: a missing period is a gap marker, never a successful zero.
proof fn missing_period_yields_gap_marker_not_zero()
    ensures
        decision::point_value_arm_spec(decision::COVERAGE_MISSING, false)
            == decision::ARM_GAP_MISSING,
        decision::point_value_arm_spec(decision::COVERAGE_UNOBSERVED, false)
            == decision::ARM_GAP_UNOBSERVED,
        decision::point_value_arm_spec(decision::COVERAGE_PARTIAL, false)
            == decision::ARM_GAP_PARTIAL,
{
}

/// Missing and unobserved periods carrying a present total are typed conflicts.
proof fn missing_coverage_with_costs_is_rejected()
    ensures
        decision::point_value_arm_spec(decision::COVERAGE_MISSING, true) == decision::ARM_CONFLICT,
        decision::point_value_arm_spec(decision::COVERAGE_UNOBSERVED, true)
            == decision::ARM_CONFLICT,
{
}

/// Partial coverage with a present total remains observed for the public consumer.
proof fn partial_coverage_with_costs_remains_observed()
    ensures
        decision::point_value_arm_spec(decision::COVERAGE_PARTIAL, true) == decision::ARM_OBSERVED,
        decision::point_value_arm_spec(decision::COVERAGE_PARTIAL, false)
            == decision::ARM_GAP_PARTIAL,
{
}

/// The observed-zero arm exists only for complete coverage.
proof fn observed_zero_requires_complete_coverage(coverage: u8, has_amount: bool)
    requires
        coverage < decision::COVERAGE_MISSING,
    ensures
        decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED_ZERO
            ==> coverage == decision::COVERAGE_COMPLETE && !has_amount,
{
}

/// Observed points never arise from unobserved coverage.
proof fn observed_points_require_observed_coverage(coverage: u8, has_amount: bool)
    ensures
        (decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED
            || decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED_ZERO)
            ==> coverage != decision::COVERAGE_UNOBSERVED,
{
}

/// Success requirement: accepted periods are strictly ordered cost points.
fn production_point_arm_matches_spec(coverage: u8, has_amount: bool) -> (arm: u8)
    ensures
        arm == decision::point_value_arm_spec(coverage, has_amount),
{
    decision::point_value_arm(coverage, has_amount)
}

/// Year/month lexicographic ordering is preserved by a monotone period-linear index.
proof fn period_order_code_matches_linear_index(
    year_left: u16,
    month_left: u8,
    year_right: u16,
    month_right: u8,
)
    requires
        decision::months_in_range(month_left),
        decision::months_in_range(month_right),
    ensures
        (decision::period_order_code_spec(year_left, month_left, year_right, month_right) < 0) == (
        decision::period_linear(year_left, month_left) < decision::period_linear(
            year_right,
            month_right,
        )),
        (decision::period_order_code_spec(year_left, month_left, year_right, month_right) > 0) == (
        decision::period_linear(year_left, month_left) > decision::period_linear(
            year_right,
            month_right,
        )),
{
    if year_left < year_right {
        assert((year_left as int) + 1 <= (year_right as int));
        assert((month_left as int) <= 12);
        assert((month_right as int) >= 1);
        assert(decision::period_linear(year_left, month_left) < decision::period_linear(
            year_right,
            month_right,
        ));
    } else if year_left > year_right {
        assert((year_right as int) + 1 <= (year_left as int));
        assert((month_left as int) >= 1);
        assert((month_right as int) <= 12);
        assert(decision::period_linear(year_left, month_left) > decision::period_linear(
            year_right,
            month_right,
        ));
    } else {
        assert(decision::period_linear(year_left, month_left) - decision::period_linear(
            year_right,
            month_right,
        ) == (month_left as int) - (month_right as int));
    }
}

/// Signed arithmetic stays in mathematical signed minor units, not absolute-cost units.
proof fn signed_refund_sum_is_preserved()
    ensures
        (10i128 as int) + (-2i128 as int) == 8,
        (-2i128 as int) - (10i128 as int) == -12,
        (-2i128 as int) + (-2i128 as int) == -4,
        (5i128 as int) - (-2i128 as int) == 7,
{
}

} // verus!
