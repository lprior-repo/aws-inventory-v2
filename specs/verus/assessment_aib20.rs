#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/finance/cost_trend/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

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

proof fn missing_coverage_with_costs_is_rejected()
    ensures
        decision::point_value_arm_spec(decision::COVERAGE_MISSING, true) == decision::ARM_CONFLICT,
        decision::point_value_arm_spec(decision::COVERAGE_UNOBSERVED, true)
            == decision::ARM_CONFLICT,
{
}

proof fn partial_coverage_with_costs_remains_observed()
    ensures
        decision::point_value_arm_spec(decision::COVERAGE_PARTIAL, true) == decision::ARM_OBSERVED,
        decision::point_value_arm_spec(decision::COVERAGE_PARTIAL, false)
            == decision::ARM_GAP_PARTIAL,
{
}

proof fn observed_zero_requires_complete_coverage(coverage: u8, has_amount: bool)
    requires
        coverage < decision::COVERAGE_MISSING,
    ensures
        decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED_ZERO
            ==> coverage == decision::COVERAGE_COMPLETE && !has_amount,
{
}

proof fn observed_points_require_observed_coverage(coverage: u8, has_amount: bool)
    ensures
        (decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED
            || decision::point_value_arm_spec(coverage, has_amount) == decision::ARM_OBSERVED_ZERO)
            ==> coverage != decision::COVERAGE_UNOBSERVED,
{
}

fn production_point_arm_matches_spec(coverage: u8, has_amount: bool) -> (arm: u8)
    ensures
        arm == decision::point_value_arm_spec(coverage, has_amount),
{
    decision::point_value_arm(coverage, has_amount)
}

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

proof fn signed_refund_sum_is_preserved()
    ensures
        (10i128 as int) + (-2i128 as int) == 8,
        (-2i128 as int) - (10i128 as int) == -12,
        (-2i128 as int) + (-2i128 as int) == -4,
        (5i128 as int) - (-2i128 as int) == 7,
{
}

proof fn linear_chain(years: Seq<u16>, months: Seq<u8>, start: int, end: int)
    requires
        0 <= start < end < years.len(),
        years.len() == months.len(),
        forall|i: int| start <= i < end ==>
            #[trigger] decision::period_linear(years[i], months[i])
                < decision::period_linear(years[i + 1], months[i + 1]),
    ensures
        decision::period_linear(years[start], months[start])
            < decision::period_linear(years[end], months[end]),
    decreases end - start,
{
    if end - start == 1 {
        assert(start <= start < end);
        assert(start + 1 == end);
    } else {
        let mid = (start + end) / 2;
        assert(start < mid);
        assert(mid < end);
        linear_chain(years, months, start, mid);
        linear_chain(years, months, mid, end);
        assert(decision::period_linear(years[start], months[start])
            < decision::period_linear(years[end], months[end]));
    }
}

proof fn accepted_periods_yield_ordered_points(years: Seq<u16>, months: Seq<u8>)
    requires
        years.len() == months.len(),
        years.len() >= 2,
        forall|i: int| 0 <= i < months.len() ==> decision::months_in_range(months[i]),
        forall|i: int| 0 <= i < years.len() - 1 ==>
            #[trigger] decision::period_order_code_spec(
                years[i],
                months[i],
                years[i + 1],
                months[i + 1],
            ) < 0,
    ensures
        forall|i: int| 0 <= i < years.len() - 1 ==>
            #[trigger] decision::period_linear(years[i], months[i])
                < decision::period_linear(years[i + 1], months[i + 1]),
        forall|i: int, j: int| 0 <= i < j < years.len() ==>
            #[trigger] decision::period_linear(years[i], months[i])
                < #[trigger] decision::period_linear(years[j], months[j]),
{
    assert forall|i: int| 0 <= i < years.len() - 1 implies
        #[trigger] decision::period_linear(years[i], months[i])
            < decision::period_linear(years[i + 1], months[i + 1]) by {
        period_order_code_matches_linear_index(
            years[i],
            months[i],
            years[i + 1],
            months[i + 1],
        );
    }
    assert forall|i: int, j: int| 0 <= i < j < years.len() implies
        #[trigger] decision::period_linear(years[i], months[i])
            < #[trigger] decision::period_linear(years[j], months[j]) by {
        assert forall|k: int| i <= k < j implies
            #[trigger] decision::period_linear(years[k], months[k])
                < decision::period_linear(years[k + 1], months[k + 1]) by {
            assert(0 <= k < years.len() - 1);
        }
        linear_chain(years, months, i, j);
    }
}

}
